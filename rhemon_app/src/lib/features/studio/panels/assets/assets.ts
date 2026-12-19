// SPDX-License-Identifier: AGPL-3.0-only

import { listUncitedSources, numberCitedSources } from '#lib/features/documents/citations.ts';
import { toPlainText } from '#lib/features/documents/content.ts';
import { listReadingOrder, type DocumentTree } from '#lib/features/documents/tree.ts';
import type {
	ArticleDocument,
	AssetId,
	CslItem,
	NodeId,
	SourceId
} from '#lib/features/documents/types.ts';
import { formatCitation } from '#lib/features/reader/citation-style.ts';
import { describeSourceByline, describeSourceTitle } from '../../sources/source-labels.ts';

export interface FigureAsset {
	id: NodeId;
	media: AssetId | undefined;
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

const MISSING_ALT = 'Figure without alternative text';
const DECORATIVE_FIGURE = 'Decorative figure';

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
				media: typeof node.media === 'string' ? node.media : undefined,
				label: alt ?? (decorative ? DECORATIVE_FIGURE : MISSING_ALT),
				caption: toPlainText(node.caption).trim(),
				decorative
			}
		];
	});
}

function describeSource(id: SourceId, item: CslItem, number: number | undefined): SourceEntry {
	return {
		id,
		number,
		title: describeSourceTitle(item),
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
