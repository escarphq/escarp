// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import { findCitableSource, numberCitedSources } from '#lib/features/documents/citations.ts';
import { listKnownInlines } from '#lib/features/documents/content.ts';
import { listInlineContents } from '#lib/features/documents/element-contents.ts';
import { listReadingOrder, type DocumentTree } from '#lib/features/documents/tree.ts';
import type { ArticleDocument, DocumentNode, SourceId } from '#lib/features/documents/types.ts';
import { describeSourceByline, describeSourceTitle } from '../sources/source-labels.ts';

export interface NodeCitation {
	sourceId: SourceId;
	number: number | undefined;
	title: string;
	byline: string;
	occurrences: number;
}

function countCitedSources(node: DocumentNode): Map<SourceId, number> {
	const counts = new Map<SourceId, number>();
	for (const content of listInlineContents(node)) {
		for (const inline of listKnownInlines(content)) {
			if (inline.type !== 'citation') continue;
			for (const sourceId of inline.sources) {
				counts.set(sourceId, (counts.get(sourceId) ?? 0) + 1);
			}
		}
	}
	return counts;
}

function describeCitation(
	document: ArticleDocument,
	sourceId: SourceId,
	number: number | undefined,
	occurrences: number
): NodeCitation {
	if (!Object.hasOwn(document.sources, sourceId)) {
		return { sourceId, number, title: m.studio_citation_missing_source(), byline: '', occurrences };
	}
	const item = findCitableSource(document, sourceId)?.csl;
	if (item === undefined) {
		return { sourceId, number, title: m.studio_source_removed(), byline: '', occurrences };
	}
	return {
		sourceId,
		number,
		title: describeSourceTitle(item),
		byline: describeSourceByline(item),
		occurrences
	};
}

export function listNodeCitations(
	document: ArticleDocument,
	tree: DocumentTree,
	node: DocumentNode
): NodeCitation[] {
	const counts = countCitedSources(node);
	if (counts.size === 0) return [];
	const numbers = numberCitedSources(document, listReadingOrder(document, tree));
	return [...counts]
		.map(([sourceId, occurrences]) =>
			describeCitation(document, sourceId, numbers.get(sourceId), occurrences)
		)
		.sort((a, b) => (a.number ?? Infinity) - (b.number ?? Infinity));
}
