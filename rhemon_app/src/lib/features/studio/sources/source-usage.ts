// SPDX-License-Identifier: AGPL-3.0-only

import { findCitableSource } from '#lib/features/documents/citations.ts';
import { listKnownInlines } from '#lib/features/documents/content.ts';
import { listInlineContents } from '#lib/features/documents/element-contents.ts';
import { listReadingOrder, type DocumentTree } from '#lib/features/documents/tree.ts';
import type { ArticleDocument, NodeId, SourceId } from '#lib/features/documents/types.ts';
import { describeNode } from '../elements/registry.ts';
import { listSourceEntries, type SourceEntry } from '../panels/assets/assets.ts';

export interface SourceUsage {
	count: number;
	nodeIds: NodeId[];
}

export interface CitingElement {
	id: NodeId;
	label: string;
}

export interface SourceOverview extends SourceEntry {
	editable: boolean;
	count: number;
	elements: CitingElement[];
}

export function listSourceUsage(
	document: ArticleDocument,
	readingOrder: readonly NodeId[]
): Map<SourceId, SourceUsage> {
	const usage = new Map<SourceId, SourceUsage>();
	for (const nodeId of readingOrder) {
		const node = document.nodes[nodeId];
		if (!node) continue;
		for (const content of listInlineContents(node)) {
			for (const inline of listKnownInlines(content)) {
				if (inline.type !== 'citation') continue;
				for (const sourceId of new Set(inline.sources)) {
					const entry = usage.get(sourceId) ?? { count: 0, nodeIds: [] };
					entry.count += 1;
					if (entry.nodeIds.at(-1) !== nodeId) entry.nodeIds.push(nodeId);
					usage.set(sourceId, entry);
				}
			}
		}
	}
	return usage;
}

export function listSourceOverviews(
	document: ArticleDocument,
	tree: DocumentTree
): SourceOverview[] {
	const usage = listSourceUsage(document, listReadingOrder(document, tree));
	return listSourceEntries(document, tree).map((entry) => {
		const { count = 0, nodeIds = [] } = usage.get(entry.id) ?? {};
		return {
			...entry,
			editable: findCitableSource(document, entry.id) !== undefined,
			count,
			elements: nodeIds.map((id) => ({ id, label: describeNode(document.nodes[id], document) }))
		};
	});
}
