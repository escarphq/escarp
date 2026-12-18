// SPDX-License-Identifier: AGPL-3.0-only

import { listUncitedSources, numberCitedSources } from '#lib/features/documents/citations.ts';
import { toPlainText } from '#lib/features/documents/content.ts';
import { listReadingOrder, type DocumentTree } from '#lib/features/documents/tree.ts';
import type {
	ArticleDocument,
	CslItem,
	CslName,
	NodeId,
	SourceId
} from '#lib/features/documents/types.ts';
import { formatCitation } from '#lib/features/reader/citation-style.ts';

export interface FigureAsset {
	id: NodeId;
	label: string;
	caption: string;
	decorative: boolean;
}

export interface SourceEntry {
	id: SourceId;
	number: number | undefined;
	title: string;
	byline: string;
	citation: string;
}

export const UNTITLED_SOURCE = 'Untitled source';
const MISSING_ALT = 'Figure without alternative text';
const DECORATIVE_FIGURE = 'Decorative figure';
const MANY_NAMES = 3;

function readText(value: unknown): string | undefined {
	if (typeof value === 'number' && Number.isFinite(value)) return String(value);
	if (typeof value !== 'string') return undefined;
	const text = value.trim();
	return text === '' ? undefined : text;
}

export function listFigureAssets(document: ArticleDocument, tree: DocumentTree): FigureAsset[] {
	return listReadingOrder(document, tree).flatMap((id) => {
		const node = document.nodes[id];
		if (node.type !== 'figure') return [];
		const decorative = node.decorative === true;
		const alt = readText(node.alt);
		return [
			{
				id,
				label: alt ?? (decorative ? DECORATIVE_FIGURE : MISSING_ALT),
				caption: toPlainText(node.caption).trim(),
				decorative
			}
		];
	});
}

function readNames(names: unknown): string[] {
	if (!Array.isArray(names)) return [];
	return names.flatMap((name: CslName) => {
		const text = readText(name?.literal) ?? readText(name?.family) ?? readText(name?.given);
		return text === undefined ? [] : [text];
	});
}

function formatNameList(names: readonly string[]): string | undefined {
	if (names.length === 0) return undefined;
	if (names.length >= MANY_NAMES) return `${names[0]} et al.`;
	return names.join(' & ');
}

function readYear(item: CslItem): string | undefined {
	const year: unknown = item.issued?.['date-parts']?.[0]?.[0];
	return readText(year) ?? readText(item.issued?.literal) ?? readText(item.issued?.raw);
}

export function describeSourceByline(item: CslItem): string {
	const contributors =
		formatNameList(readNames(item.author)) ??
		formatNameList(readNames(item.editor)) ??
		readText(item['container-title']) ??
		readText(item.publisher);
	return [contributors, readYear(item)].filter(Boolean).join(', ');
}

function describeSource(id: SourceId, item: CslItem, number: number | undefined): SourceEntry {
	return {
		id,
		number,
		title: readText(item.title) ?? UNTITLED_SOURCE,
		byline: describeSourceByline(item),
		citation: formatCitation(item)
			.map((segment) => segment.text)
			.join('')
	};
}

export function listSourceEntries(document: ArticleDocument, tree: DocumentTree): SourceEntry[] {
	const numbers = numberCitedSources(document, listReadingOrder(document, tree));
	const cited = [...numbers.keys()];
	const uncited = listUncitedSources(document, numbers);
	return [...cited, ...uncited].map((id) =>
		describeSource(id, document.sources[id].csl, numbers.get(id))
	);
}
