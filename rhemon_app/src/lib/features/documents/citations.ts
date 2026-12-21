// SPDX-License-Identifier: AGPL-3.0-only

import { listKnownInlines } from './content.ts';
import { listInlineContents } from './element-contents.ts';
import type { ArticleDocument, CitableSource, NodeId, SourceId } from './types.ts';

export function findCitableSource(
	document: ArticleDocument,
	sourceId: SourceId
): CitableSource | undefined {
	const source = Object.hasOwn(document.sources, sourceId) ? document.sources[sourceId] : undefined;
	if (!source || source.redacted === true) return undefined;
	return 'csl' in source ? (source as CitableSource) : undefined;
}

export function isRedactedSource(document: ArticleDocument, sourceId: SourceId): boolean {
	return Object.hasOwn(document.sources, sourceId) && document.sources[sourceId].redacted === true;
}

export function numberCitedSources(
	document: ArticleDocument,
	readingOrder: readonly NodeId[]
): Map<SourceId, number> {
	const numbers = new Map<SourceId, number>();
	for (const id of readingOrder) {
		for (const content of listInlineContents(document.nodes[id])) {
			for (const inline of listKnownInlines(content)) {
				if (inline.type !== 'citation') continue;
				for (const sourceId of inline.sources) {
					if (numbers.has(sourceId) || !Object.hasOwn(document.sources, sourceId)) continue;
					numbers.set(sourceId, numbers.size + 1);
				}
			}
		}
	}
	return numbers;
}

export function listUncitedSources(
	document: ArticleDocument,
	citationNumbers: ReadonlyMap<SourceId, number>
): SourceId[] {
	return Object.keys(document.sources).filter((sourceId) => !citationNumbers.has(sourceId));
}
