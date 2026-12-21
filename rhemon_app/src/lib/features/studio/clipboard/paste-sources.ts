// SPDX-License-Identifier: AGPL-3.0-only

import { findCitableSource, isRedactedSource } from '#lib/features/documents/citations.ts';
import { setSource, type Operation } from '#lib/features/documents/operations.ts';
import type { ArticleDocument, CslItem, SourceId } from '#lib/features/documents/types.ts';
import { isRecord } from '../canvas/value-rules.ts';
import { isSameValue } from '../drafts/same-document.ts';
import { listCitedSources, type ClipboardContent } from './clipboard-content.ts';

export interface PastedSources {
	operations: readonly Operation[];
	ids: ReadonlyMap<SourceId, SourceId>;
	missing: number;
}

function listCitableEntries(document: ArticleDocument): [SourceId, CslItem][] {
	return Object.keys(document.sources)
		.sort()
		.flatMap((id) => {
			const source = findCitableSource(document, id);
			return source ? [[id, source.csl] as [SourceId, CslItem]] : [];
		});
}

function findIdenticalSource(
	entries: readonly [SourceId, CslItem][],
	csl: CslItem
): SourceId | undefined {
	return entries.find(([, existing]) => isSameValue(existing, csl))?.[0];
}

export function resolvePastedSources(
	document: ArticleDocument,
	{ nodes, sources }: ClipboardContent,
	createId: () => SourceId
): PastedSources {
	const operations: Operation[] = [];
	const ids = new Map<SourceId, SourceId>();
	const citable = listCitableEntries(document);
	const cited = listCitedSources(Object.values(nodes));
	for (const id of cited) {
		const copied = Object.hasOwn(sources, id) ? sources[id] : undefined;
		const existing = Object.hasOwn(document.sources, id) ? document.sources[id] : undefined;
		const reusable =
			existing &&
			(!copied || isRedactedSource(document, id) || isSameValue(existing.csl, copied.csl));
		if (reusable) {
			ids.set(id, id);
			continue;
		}
		if (!copied) continue;
		const identical = findIdenticalSource(citable, copied.csl);
		if (identical !== undefined) {
			ids.set(id, identical);
			continue;
		}
		const added = createId();
		ids.set(id, added);
		citable.push([added, copied.csl]);
		operations.push(setSource(added, { csl: copied.csl }));
	}
	return { operations, ids, missing: cited.length - ids.size };
}

export function remapCitations(value: unknown, ids: ReadonlyMap<SourceId, SourceId>): unknown {
	if (Array.isArray(value)) {
		return value.flatMap((entry: unknown) => {
			if (!isRecord(entry) || entry.type !== 'citation' || !Array.isArray(entry.sources)) {
				return [remapCitations(entry, ids)];
			}
			const sources = [
				...new Set((entry.sources as SourceId[]).flatMap((id) => ids.get(id) ?? []))
			];
			return sources.length === 0 ? [] : [{ ...entry, sources }];
		});
	}
	if (!isRecord(value)) return value;
	return Object.fromEntries(
		Object.entries(value).map(([field, entry]) => [field, remapCitations(entry, ids)])
	);
}
