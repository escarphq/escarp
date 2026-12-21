// SPDX-License-Identifier: AGPL-3.0-only

import { findCitableSource } from '#lib/features/documents/citations.ts';
import { listKnownInlines } from '#lib/features/documents/content.ts';
import { hasCaptionField, listInlineContents } from '#lib/features/documents/element-contents.ts';
import {
	applyTransaction,
	setNodeField,
	setSource,
	type Operation
} from '#lib/features/documents/operations.ts';
import type {
	ArticleDocument,
	DocumentNode,
	NodeId,
	SourceId
} from '#lib/features/documents/types.ts';

type Fields = Record<string, unknown>;

interface FieldChange {
	field: string;
	value: unknown;
}

function isFields(value: unknown): value is Fields {
	return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function withoutSource(content: unknown, sourceId: SourceId): unknown {
	if (!Array.isArray(content)) return content;
	let changed = false;
	const next = content.flatMap((inline: unknown) => {
		if (!isFields(inline) || inline.type !== 'citation' || !Array.isArray(inline.sources)) {
			return [inline];
		}
		const sources = inline.sources.filter((source) => source !== sourceId);
		if (sources.length === inline.sources.length) return [inline];
		changed = true;
		return sources.length === 0 ? [] : [{ ...inline, sources }];
	});
	return changed ? next : content;
}

function isEmptyContent(value: unknown): boolean {
	return Array.isArray(value) && value.length === 0;
}

function changeFields(
	record: Fields,
	fields: readonly string[],
	sourceId: SourceId,
	omitWhenEmpty: readonly string[] = []
): Fields {
	let next = record;
	for (const field of fields) {
		if (!Object.hasOwn(record, field)) continue;
		const content = withoutSource(record[field], sourceId);
		if (content === record[field]) continue;
		next = { ...next, [field]: content };
		if (omitWhenEmpty.includes(field) && isEmptyContent(content)) delete next[field];
	}
	return next;
}

function changeRecords(value: unknown, change: (record: Fields) => Fields): unknown {
	if (!Array.isArray(value)) return value;
	const next = value.map((item: unknown) => (isFields(item) ? change(item) : item));
	return next.every((item, index) => item === value[index]) ? value : next;
}

function changeBlock(block: Fields, sourceId: SourceId): Fields {
	switch (block.type) {
		case 'paragraph':
			return changeFields(block, ['content'], sourceId);
		case 'quote':
			return changeFields(block, ['content', 'attribution'], sourceId, ['attribution']);
		case 'list': {
			const items = changeRecords(block.items, (item) => changeFields(item, ['content'], sourceId));
			return items === block.items ? block : { ...block, items };
		}
		default:
			return block;
	}
}

function changeRows(rows: unknown, sourceId: SourceId): unknown {
	return changeRecords(rows, (row) => {
		const cells = changeRecords(row.cells, (cell) => changeFields(cell, ['content'], sourceId));
		return cells === row.cells ? row : { ...row, cells };
	});
}

function listOwnChanges(node: DocumentNode, sourceId: SourceId): FieldChange[] {
	switch (node.type) {
		case 'heading':
			return [{ field: 'content', value: withoutSource(node.content, sourceId) }];
		case 'text':
			return [
				{
					field: 'blocks',
					value: changeRecords(node.blocks, (block) => changeBlock(block, sourceId))
				}
			];
		case 'facts':
			return [
				{
					field: 'entries',
					value: changeRecords(node.entries, (entry) =>
						changeFields(entry, ['label', 'value'], sourceId)
					)
				}
			];
		case 'table':
			return [{ field: 'rows', value: changeRows(node.rows, sourceId) }];
		default:
			return [];
	}
}

function listNodeChanges(node: DocumentNode, sourceId: SourceId): FieldChange[] {
	const changes = listOwnChanges(node, sourceId);
	if (!hasCaptionField(node) || node.caption === undefined) return changes;
	const caption = withoutSource(node.caption, sourceId);
	return [...changes, { field: 'caption', value: isEmptyContent(caption) ? undefined : caption }];
}

export function countSourceCitations(document: ArticleDocument, sourceId: SourceId): number {
	return Object.values(document.nodes)
		.flatMap(listInlineContents)
		.flatMap(listKnownInlines)
		.filter((inline) => inline.type === 'citation' && inline.sources.includes(sourceId)).length;
}

export function planSourceRemoval(
	document: ArticleDocument,
	sourceId: SourceId
): Operation[] | undefined {
	if (!findCitableSource(document, sourceId)) return undefined;
	const operations = Object.entries(document.nodes).flatMap(([id, node]: [NodeId, DocumentNode]) =>
		listNodeChanges(node, sourceId)
			.filter(({ field, value }) => value !== node[field])
			.map(({ field, value }) => setNodeField(id, field, value))
	);
	const { document: next } = applyTransaction(document, { label: '', operations });
	if (countSourceCitations(next, sourceId) > 0) return undefined;
	return [...operations, setSource(sourceId, undefined)];
}
