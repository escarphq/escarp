// SPDX-License-Identifier: AGPL-3.0-only

import type { DocumentTree } from '#lib/features/documents/tree.ts';
import type { ArticleDocument, DocumentNode, NodeId } from '#lib/features/documents/types.ts';
import { describeNode, isLocked, resolveElement, type EditorMode } from '../elements/registry.ts';
import type { ElementEntry, OutlineEntry } from './types.ts';

export function createElementEntry(id: NodeId, node: DocumentNode, mode: EditorMode): ElementEntry {
	const definition = resolveElement(node);
	return {
		id,
		label: describeNode(node),
		typeLabel: definition.label,
		icon: definition.icon,
		locked: isLocked(node, mode)
	};
}

export function listOutlineEntries(
	document: ArticleDocument,
	tree: DocumentTree,
	mode: EditorMode
): OutlineEntry[] {
	const entries: OutlineEntry[] = [];
	const inReadingOrder = (id: NodeId) => document.nodes[id].type !== 'shape';

	function visit(id: NodeId, depth: number) {
		const childIds = (tree.children.get(id) ?? []).filter(inReadingOrder);
		entries.push({
			...createElementEntry(id, document.nodes[id], mode),
			depth,
			hasChildren: childIds.length > 0
		});
		for (const childId of childIds) visit(childId, depth + 1);
	}

	if (tree.root !== undefined) visit(tree.root, 0);
	return entries;
}
