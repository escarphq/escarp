// SPDX-License-Identifier: AGPL-3.0-only

import type { DocumentNode } from './types.ts';

type ElementRecord = Record<string, unknown>;

function isRecord(value: unknown): value is ElementRecord {
	return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function mapRecords(value: unknown, change: (record: ElementRecord) => ElementRecord): unknown {
	if (!Array.isArray(value)) return value;
	return (value as unknown[]).map((entry) => (isRecord(entry) ? change(entry) : entry));
}

function remintInlines(content: unknown, createId: () => string): unknown {
	return mapRecords(content, (inline) =>
		inline.type === 'citation' ? { ...inline, id: createId() } : inline
	);
}

function remintBlock(block: ElementRecord, createId: () => string): ElementRecord {
	if (block.type === 'paragraph') {
		return { ...block, id: createId(), content: remintInlines(block.content, createId) };
	}
	if (block.type === 'quote') {
		const content = remintInlines(block.content, createId);
		return block.attribution === undefined
			? { ...block, id: createId(), content }
			: {
					...block,
					id: createId(),
					content,
					attribution: remintInlines(block.attribution, createId)
				};
	}
	if (block.type !== 'list') return block;
	const items = mapRecords(block.items, (item) => ({
		...item,
		id: createId(),
		content: remintInlines(item.content, createId)
	}));
	return { ...block, id: createId(), items };
}

function remintCaption(node: DocumentNode, createId: () => string): DocumentNode {
	return node.caption === undefined
		? node
		: { ...node, caption: remintInlines(node.caption, createId) };
}

export function remintElementIds(node: DocumentNode, createId: () => string): DocumentNode {
	switch (node.type) {
		case 'heading':
			return { ...node, content: remintInlines(node.content, createId) };
		case 'figure':
		case 'chart':
		case 'formula':
			return remintCaption(node, createId);
		case 'table':
			return {
				...remintCaption(node, createId),
				rows: mapRecords(node.rows, (row) => ({
					...row,
					cells: mapRecords(row.cells, (cell) => ({
						...cell,
						id: createId(),
						content: remintInlines(cell.content, createId)
					}))
				}))
			};
		case 'text':
			return { ...node, blocks: mapRecords(node.blocks, (block) => remintBlock(block, createId)) };
		case 'facts':
			return {
				...node,
				entries: mapRecords(node.entries, (entry) => ({
					...entry,
					id: createId(),
					label: remintInlines(entry.label, createId),
					value: remintInlines(entry.value, createId)
				}))
			};
		default:
			return node;
	}
}
