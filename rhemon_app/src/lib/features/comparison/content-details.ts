// SPDX-License-Identifier: AGPL-3.0-only

import { listKnownInlines } from '#lib/features/documents/content.ts';
import { listInlineContents } from '#lib/features/documents/element-contents.ts';
import type { DocumentNode } from '#lib/features/documents/types.ts';
import type { Change } from './api.ts';
import { readSource, toDocumentNode } from './fragments.ts';
import { hasTextChange } from './text-blocks.ts';

export interface CitedSource {
	sources: string[];
	locator?: string;
}

export interface ContentDetails {
	addedCitations: CitedSource[];
	removedCitations: CitedSource[];
	addedLinks: string[];
	removedLinks: string[];
	imageReplaced: boolean;
	altChanged: boolean;
	captionChanged: boolean;
	onlyFormatting: boolean;
	onlyOther: boolean;
}

export type SourceTitles = ReadonlyMap<string, string>;

export function describeContentDetails(change: Change): ContentDetails {
	const before = toDocumentNode(change.before);
	const after = toDocumentNode(change.after);
	const citations = findDifference(listCitations(before), listCitations(after), (citation) =>
		JSON.stringify([citation.sources, citation.locator])
	);
	const links = findDifference(listLinks(before), listLinks(after), (href) => href);
	const isFigure = after?.type === 'figure';
	const imageReplaced = isFigure && before?.media !== after.media;
	const altChanged = isFigure && before?.alt !== after.alt;
	const captionChanged =
		isFigure && JSON.stringify(before?.caption) !== JSON.stringify(after.caption);
	const isExplained =
		change.text === null ||
		hasTextChange(change.text) ||
		imageReplaced ||
		altChanged ||
		[...citations.added, ...citations.removed, ...links.added, ...links.removed].length > 0;
	return {
		addedCitations: citations.added,
		removedCitations: citations.removed,
		addedLinks: links.added,
		removedLinks: links.removed,
		imageReplaced,
		altChanged,
		captionChanged,
		onlyFormatting: !isExplained && (!isFigure || captionChanged),
		onlyOther: !isExplained && isFigure && !captionChanged
	};
}

export function collectSourceTitles(changes: readonly Change[]): SourceTitles {
	const titles = new Map<string, string>();
	for (const { target, targetId, before, after } of changes) {
		if (target !== 'source' || targetId === null) continue;
		const source = readSource(after ?? before);
		if (source?.kind !== 'citable') continue;
		const { title } = source.item;
		if (typeof title === 'string' && title.trim() !== '') titles.set(targetId, title.trim());
	}
	return titles;
}

export function listSourceTitles(
	citations: readonly CitedSource[],
	titles: SourceTitles
): string[] {
	const cited = citations.flatMap(({ sources }) => sources.map((source) => titles.get(source)));
	return [...new Set(cited.filter((title): title is string => title !== undefined))];
}

function listCitations(node: DocumentNode | null): CitedSource[] {
	return listInlines(node).flatMap((inline) =>
		inline.type === 'citation' ? { sources: inline.sources, locator: inline.locator } : []
	);
}

function listLinks(node: DocumentNode | null): string[] {
	const links = listInlines(node).flatMap((inline) =>
		inline.type === 'text'
			? inline.marks.flatMap((mark) => (mark.type === 'link' ? String(mark.href) : []))
			: []
	);
	return [...new Set(links)];
}

function listInlines(node: DocumentNode | null) {
	return node === null ? [] : listInlineContents(node).flatMap(listKnownInlines);
}

function findDifference<Item>(
	before: readonly Item[],
	after: readonly Item[],
	getKey: (item: Item) => string
): { added: Item[]; removed: Item[] } {
	return {
		added: subtract(after, before, getKey),
		removed: subtract(before, after, getKey)
	};
}

function subtract<Item>(
	items: readonly Item[],
	subtracted: readonly Item[],
	getKey: (item: Item) => string
): Item[] {
	const remaining = new Map<string, number>();
	for (const item of subtracted) {
		const key = getKey(item);
		remaining.set(key, (remaining.get(key) ?? 0) + 1);
	}
	return items.filter((item) => {
		const key = getKey(item);
		const count = remaining.get(key) ?? 0;
		if (count > 0) remaining.set(key, count - 1);
		return count === 0;
	});
}
