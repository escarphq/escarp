// SPDX-License-Identifier: AGPL-3.0-only

import type { DocumentNode } from '#lib/features/documents/types.ts';

const KNOWN_BLOCK_TYPES: ReadonlySet<unknown> = new Set(['paragraph', 'list']);
const KNOWN_INLINE_TYPES: ReadonlySet<unknown> = new Set(['text', 'citation']);
const KNOWN_MARK_TYPES: ReadonlySet<unknown> = new Set([
	'emphasis',
	'strong',
	'code',
	'subscript',
	'superscript',
	'link'
]);

function listRecords(value: unknown): Record<string, unknown>[] {
	if (!Array.isArray(value)) return [];
	return value.filter(
		(item): item is Record<string, unknown> => typeof item === 'object' && item !== null
	);
}

function isPreservedInline(inline: Record<string, unknown>): boolean {
	return (
		!KNOWN_INLINE_TYPES.has(inline.type) ||
		listRecords(inline.marks).some((mark) => !KNOWN_MARK_TYPES.has(mark.type))
	);
}

export function holdsPreservedInlines(content: unknown): boolean {
	return listRecords(content).some(isPreservedInline);
}

export function holdsPreservedBlocks(blocks: unknown): boolean {
	return listRecords(blocks).some((block) => {
		if (!KNOWN_BLOCK_TYPES.has(block.type)) return true;
		if (block.type === 'paragraph') return holdsPreservedInlines(block.content);
		return listRecords(block.items).some((item) => holdsPreservedInlines(item.content));
	});
}

export function holdsPreservedEntries(entries: unknown): boolean {
	return listRecords(entries).some(
		(entry) => holdsPreservedInlines(entry.label) || holdsPreservedInlines(entry.value)
	);
}

export function holdsPreservedContent(node: DocumentNode): boolean {
	switch (node.type) {
		case 'heading':
			return holdsPreservedInlines(node.content);
		case 'text':
			return holdsPreservedBlocks(node.blocks);
		case 'figure':
			return holdsPreservedInlines(node.caption);
		case 'facts':
			return holdsPreservedEntries(node.entries);
		default:
			return false;
	}
}
