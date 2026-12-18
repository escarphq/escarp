// SPDX-License-Identifier: AGPL-3.0-only

import { isKnownNode } from '#lib/features/documents/tree.ts';
import type { DocumentNode, KnownNodeType } from '#lib/features/documents/types.ts';

export type SelectionKind = KnownNodeType | 'unknown' | 'mixed';

function readKind(node: DocumentNode): KnownNodeType | 'unknown' {
	return isKnownNode(node) ? node.type : 'unknown';
}

export function resolveSelectionKind(nodes: readonly DocumentNode[]): SelectionKind {
	const kinds = new Set(nodes.map(readKind));
	const [only] = kinds;
	return kinds.size === 1 ? only : 'mixed';
}
