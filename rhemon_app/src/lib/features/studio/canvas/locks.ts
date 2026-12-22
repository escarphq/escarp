// SPDX-License-Identifier: AGPL-3.0-only

import { isKnownNode, type DocumentTree } from '#lib/features/documents/tree.ts';
import type { ArticleDocument, DocumentNode, NodeId } from '#lib/features/documents/types.ts';

export type LayerLock = 'own' | 'inherited';

const ROOT_TYPES: ReadonlySet<string> = new Set(['article', 'profile']);

export function isOwnLocked(node: DocumentNode | undefined): boolean {
	return node?.locked === true;
}

export function carriesLayerFields(node: DocumentNode | undefined): boolean {
	return (
		node !== undefined &&
		isKnownNode(node) &&
		!ROOT_TYPES.has(node.type) &&
		node.type !== 'redacted'
	);
}

export function mapLayerLocks(
	document: ArticleDocument,
	tree: DocumentTree
): ReadonlyMap<NodeId, LayerLock> {
	const locks = new Map<NodeId, LayerLock>();
	for (const id of tree.order) {
		if (isOwnLocked(document.nodes[id])) locks.set(id, 'own');
		if (!locks.has(id)) continue;
		for (const childId of tree.children.get(id) ?? []) locks.set(childId, 'inherited');
	}
	return locks;
}
