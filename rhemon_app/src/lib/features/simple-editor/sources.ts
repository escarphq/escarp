// SPDX-License-Identifier: AGPL-3.0-only

import { numberCitedSources } from '#lib/features/documents/citations.ts';
import { listKnownInlines } from '#lib/features/documents/content.ts';
import { listInlineContents } from '#lib/features/documents/element-contents.ts';
import { MAX_SOURCES } from '#lib/features/documents/limits.ts';
import {
	applyTransaction,
	setNodeField,
	setSource,
	type Operation
} from '#lib/features/documents/operations.ts';
import { buildDocumentTree, listReadingOrder } from '#lib/features/documents/tree.ts';
import type {
	ArticleDocument,
	DocumentNode,
	NodeId,
	SourceId
} from '#lib/features/documents/types.ts';

type Fields = Record<string, unknown>;

function isFields(value: unknown): value is Fields {
	return typeof value === 'object' && value !== null && !Array.isArray(value);
}

export function canAddSource(document: ArticleDocument): boolean {
	return Object.keys(document.sources).length < MAX_SOURCES;
}

export function numberSources(document: ArticleDocument): Map<SourceId, number> {
	return numberCitedSources(document, listReadingOrder(document, buildDocumentTree(document)));
}

export function countCitations(document: ArticleDocument, sourceId: SourceId): number {
	return Object.values(document.nodes)
		.flatMap(listInlineContents)
		.flatMap(listKnownInlines)
		.filter((inline) => inline.type === 'citation' && inline.sources.includes(sourceId)).length;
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

function mapFields(record: Fields, fields: readonly string[], sourceId: SourceId): Fields {
	const next = { ...record };
	let changed = false;
	for (const field of fields) {
		const content = withoutSource(record[field], sourceId);
		if (content === record[field]) continue;
		next[field] = content;
		changed = true;
	}
	return changed ? next : record;
}

function mapRecords(value: unknown, change: (record: Fields) => Fields): unknown {
	if (!Array.isArray(value)) return value;
	const next = value.map((item: unknown) => (isFields(item) ? change(item) : item));
	return next.every((item, index) => item === value[index]) ? value : next;
}

function changeBlock(block: Fields, sourceId: SourceId): Fields {
	if (block.type === 'paragraph') return mapFields(block, ['content'], sourceId);
	if (block.type !== 'list') return block;
	const items = mapRecords(block.items, (item) => mapFields(item, ['content'], sourceId));
	return items === block.items ? block : { ...block, items };
}

function changeNodeField(
	node: DocumentNode,
	sourceId: SourceId
): { field: string; value: unknown } | undefined {
	switch (node.type) {
		case 'heading':
			return { field: 'content', value: withoutSource(node.content, sourceId) };
		case 'text':
			return {
				field: 'blocks',
				value: mapRecords(node.blocks, (block) => changeBlock(block, sourceId))
			};
		case 'figure':
			return { field: 'caption', value: withoutSource(node.caption, sourceId) };
		case 'facts':
			return {
				field: 'entries',
				value: mapRecords(node.entries, (entry) => mapFields(entry, ['label', 'value'], sourceId))
			};
		default:
			return undefined;
	}
}

function removeCitations(document: ArticleDocument, sourceId: SourceId): Operation[] {
	return Object.entries(document.nodes).flatMap(([id, node]: [NodeId, DocumentNode]) => {
		const change = changeNodeField(node, sourceId);
		if (!change || change.value === node[change.field]) return [];
		const emptied = change.field === 'caption' && (change.value as unknown[]).length === 0;
		return [setNodeField(id, change.field, emptied ? undefined : change.value)];
	});
}

export function planSourceRemoval(
	document: ArticleDocument,
	sourceId: SourceId
): Operation[] | undefined {
	const operations = removeCitations(document, sourceId);
	const { document: next } = applyTransaction(document, { label: '', operations });
	if (countCitations(next, sourceId) > 0) return undefined;
	return [...operations, setSource(sourceId, undefined)];
}
