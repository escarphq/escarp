// SPDX-License-Identifier: AGPL-3.0-only

import type { DocumentNode, KnownMark, SimpleMarkType, SourceId } from './types.ts';

export type RenderableInline =
	| { type: 'text'; text: string; marks: KnownMark[] }
	| { type: 'citation'; sources: SourceId[]; locator: string | undefined }
	| { type: 'redaction' };

export type RenderableBlock =
	{ type: 'paragraph'; content: unknown } | { type: 'list'; ordered: boolean; items: unknown[] };

export interface RenderableFact {
	label: unknown;
	value: unknown;
}

const SIMPLE_MARK_TYPES: ReadonlySet<string> = new Set<SimpleMarkType>([
	'emphasis',
	'strong',
	'code',
	'subscript',
	'superscript'
]);

const LINK_PROTOCOLS: ReadonlySet<string> = new Set(['http:', 'https:', 'mailto:']);

function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === 'object' && value !== null;
}

function listRecords(value: unknown): Record<string, unknown>[] {
	return Array.isArray(value) ? value.filter(isRecord) : [];
}

export function resolveLinkHref(href: unknown): string | undefined {
	if (typeof href !== 'string') return undefined;
	try {
		const url = new URL(href);
		return LINK_PROTOCOLS.has(url.protocol) ? url.href : undefined;
	} catch {
		return undefined;
	}
}

export function listKnownMarks(marks: unknown): KnownMark[] {
	const knownMarks: KnownMark[] = [];
	let hasLink = false;
	for (const mark of listRecords(marks)) {
		if (typeof mark.type === 'string' && SIMPLE_MARK_TYPES.has(mark.type)) {
			knownMarks.push({ type: mark.type as SimpleMarkType });
			continue;
		}
		if (mark.type !== 'link' || hasLink) continue;
		const href = resolveLinkHref(mark.href);
		if (href === undefined) continue;
		knownMarks.push({ type: 'link', href });
		hasLink = true;
	}
	return knownMarks;
}

export function listKnownInlines(content: unknown): RenderableInline[] {
	const inlines: RenderableInline[] = [];
	for (const inline of listRecords(content)) {
		if (inline.type === 'text' && typeof inline.text === 'string') {
			inlines.push({ type: 'text', text: inline.text, marks: listKnownMarks(inline.marks) });
		} else if (inline.type === 'citation' && Array.isArray(inline.sources)) {
			inlines.push({
				type: 'citation',
				sources: inline.sources.filter((source): source is string => typeof source === 'string'),
				locator: typeof inline.locator === 'string' ? inline.locator : undefined
			});
		} else if (inline.type === 'redaction') {
			inlines.push({ type: 'redaction' });
		}
	}
	return inlines;
}

export function hasInlineContent(content: unknown): boolean {
	return listKnownInlines(content).length > 0;
}

export function hasVisibleText(content: unknown): boolean {
	return listKnownInlines(content).some((inline) =>
		inline.type === 'redaction' ? true : inline.type === 'text' && inline.text.trim() !== ''
	);
}

export function toPlainText(content: unknown): string {
	return listKnownInlines(content)
		.map((inline) => (inline.type === 'text' ? inline.text : ''))
		.join('')
		.trim();
}

export function listKnownBlocks(blocks: unknown): RenderableBlock[] {
	const knownBlocks: RenderableBlock[] = [];
	for (const block of listRecords(blocks)) {
		if (block.type === 'paragraph') {
			knownBlocks.push({ type: 'paragraph', content: block.content });
		} else if (block.type === 'list') {
			const items = listRecords(block.items).map((item) => item.content);
			knownBlocks.push({ type: 'list', ordered: block.ordered === true, items });
		}
	}
	return knownBlocks;
}

export function listFactEntries(entries: unknown): RenderableFact[] {
	return listRecords(entries).map(({ label, value }) => ({ label, value }));
}

export function listInlineContents(node: DocumentNode): unknown[] {
	switch (node.type) {
		case 'heading':
			return [node.content];
		case 'text':
			return listKnownBlocks(node.blocks).flatMap((block) =>
				block.type === 'paragraph' ? [block.content] : block.items
			);
		case 'figure':
			return [node.caption];
		case 'facts':
			return listFactEntries(node.entries).flatMap(({ label, value }) => [label, value]);
		default:
			return [];
	}
}
