// SPDX-License-Identifier: AGPL-3.0-only

import type { KnownMark, SimpleMarkType, SourceId } from './types.ts';

export type RenderableInline =
	| { type: 'text'; text: string; marks: KnownMark[] }
	| { type: 'citation'; sources: SourceId[]; locator: string | undefined }
	| { type: 'redaction' }
	| { type: 'math'; tex: string; alt: string | undefined };

export type RenderableBlock =
	| { type: 'paragraph'; content: unknown }
	| { type: 'quote'; content: unknown; attribution: unknown }
	| { type: 'list'; ordered: boolean; items: unknown[] };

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

function isFormulaSource(tex: unknown): tex is string {
	return typeof tex === 'string' && tex.trim() !== '';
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
		} else if (inline.type === 'math' && isFormulaSource(inline.tex)) {
			const alt = typeof inline.alt === 'string' && inline.alt !== '' ? inline.alt : undefined;
			inlines.push({ type: 'math', tex: inline.tex, alt });
		}
	}
	return inlines;
}

export function hasInlineContent(content: unknown): boolean {
	return listKnownInlines(content).length > 0;
}

export function hasVisibleText(content: unknown): boolean {
	return listKnownInlines(content).some((inline) =>
		inline.type === 'text' ? inline.text.trim() !== '' : inline.type !== 'citation'
	);
}

function readPlainText(inline: RenderableInline): string {
	if (inline.type === 'text') return inline.text;
	return inline.type === 'math' ? (inline.alt ?? inline.tex) : '';
}

export function toPlainText(content: unknown): string {
	return listKnownInlines(content).map(readPlainText).join('').trim();
}

export function listKnownBlocks(blocks: unknown): RenderableBlock[] {
	const knownBlocks: RenderableBlock[] = [];
	for (const block of listRecords(blocks)) {
		if (block.type === 'paragraph') {
			knownBlocks.push({ type: 'paragraph', content: block.content });
		} else if (block.type === 'quote') {
			const { content, attribution } = block;
			knownBlocks.push({ type: 'quote', content, attribution });
		} else if (block.type === 'list') {
			const items = listRecords(block.items).map((item) => item.content);
			knownBlocks.push({ type: 'list', ordered: block.ordered === true, items });
		}
	}
	return knownBlocks;
}

export function listBlockContents(block: RenderableBlock): unknown[] {
	if (block.type === 'list') return block.items;
	return block.type === 'quote' ? [block.content, block.attribution] : [block.content];
}

export function listFactEntries(entries: unknown): RenderableFact[] {
	return listRecords(entries).map(({ label, value }) => ({ label, value }));
}
