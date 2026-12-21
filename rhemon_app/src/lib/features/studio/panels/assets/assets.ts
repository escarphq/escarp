// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import {
	findCitableSource,
	listUncitedSources,
	numberCitedSources
} from '#lib/features/documents/citations.ts';
import { toPlainText } from '#lib/features/documents/content.ts';
import { listBackgroundReferences } from '#lib/features/documents/media-references.ts';
import { listReadingOrder, type DocumentTree } from '#lib/features/documents/tree.ts';
import type {
	ArticleDocument,
	AssetId,
	CslItem,
	NodeId,
	SourceId
} from '#lib/features/documents/types.ts';
import { formatCitation } from '#lib/features/reader/citation-style.ts';
import { describeNode } from '../../elements/registry.ts';
import { describeSourceByline, describeSourceTitle } from '../../sources/source-labels.ts';

export interface FigureAsset {
	id: NodeId;
	media: AssetId | undefined;
	label: string;
	caption: string;
	decorative: boolean;
}

export interface BackgroundAsset {
	id: NodeId;
	media: AssetId;
	label: string;
}

export interface SourceEntry {
	id: SourceId;
	number: number | undefined;
	title: string;
	byline: string;
	citation: string;
}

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
				label:
					alt ?? (decorative ? m.studio_assets_decorative_figure() : m.studio_assets_missing_alt()),
				caption: toPlainText(node.caption).trim(),
				decorative
			}
		];
	});
}

export function listBackgroundAssets(
	document: ArticleDocument,
	tree: DocumentTree
): BackgroundAsset[] {
	return listBackgroundReferences(document, tree.order).map(({ nodeId, media }) => ({
		id: nodeId,
		media,
		label: m.studio_assets_background({ element: describeNode(document.nodes[nodeId]) })
	}));
}

function describeSource(
	id: SourceId,
	item: CslItem | undefined,
	number: number | undefined
): SourceEntry {
	if (item === undefined) {
		return {
			id,
			number,
			title: m.studio_source_removed(),
			byline: '',
			citation: m.studio_source_removed()
		};
	}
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
		describeSource(id, findCitableSource(document, id)?.csl, numbers.get(id))
	);
}
