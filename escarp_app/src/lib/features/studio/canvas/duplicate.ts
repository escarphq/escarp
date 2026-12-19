// SPDX-License-Identifier: AGPL-3.0-only

import { BREAKPOINTS } from '#lib/features/documents/layout.ts';
import type { InsertNodeOperation } from '#lib/features/documents/operations.ts';
import { buildDocumentTree, type DocumentTree } from '#lib/features/documents/tree.ts';
import type {
	ArticleDocument,
	DocumentNode,
	Frames,
	NodeId
} from '#lib/features/documents/types.ts';
import { findTopZ } from './transforms.ts';

const DUPLICATE_OFFSET = 16;

const COPYABLE_FIELDS: ReadonlyMap<string, ReadonlySet<string>> = new Map([
	['shape', new Set(['type', 'shape', 'fill', 'frames'])],
	[
		'path',
		new Set(['type', 'width', 'height', 'points', 'closed', 'fill', 'stroke', 'alt', 'frames'])
	],
	['group', new Set(['type', 'children', 'layouts', 'frames'])]
]);

function isCopyable(document: ArticleDocument, tree: DocumentTree, id: NodeId): boolean {
	const node = document.nodes[id];
	const fields = node && COPYABLE_FIELDS.get(node.type);
	if (!fields || !Object.keys(node).every((field) => fields.has(field))) return false;
	return (tree.children.get(id) ?? []).every((child) => isCopyable(document, tree, child));
}

export function describeDuplicateBlocker(
	document: ArticleDocument,
	ids: readonly NodeId[]
): string | undefined {
	if (ids.length === 0) return 'Select an element first.';
	const tree = buildDocumentTree(document);
	return ids.every((id) => isCopyable(document, tree, id))
		? undefined
		: 'Only drawings, shapes and groups of them can be duplicated yet.';
}

function moveCopy(node: DocumentNode, document: ArticleDocument, rank: number): DocumentNode {
	const frames = node.frames as Frames | undefined;
	if (!frames) return node;
	const moved: Frames = { ...frames };
	for (const breakpoint of BREAKPOINTS) {
		const frame = frames[breakpoint];
		if (!frame) continue;
		moved[breakpoint] = {
			...frame,
			x: frame.x + DUPLICATE_OFFSET,
			y: frame.y + DUPLICATE_OFFSET,
			z: findTopZ(document, breakpoint) + 1 + rank
		};
	}
	return { ...node, frames: moved };
}

export function duplicateNodes(
	document: ArticleDocument,
	ids: readonly NodeId[],
	createId: () => NodeId
): InsertNodeOperation[] {
	const tree = buildDocumentTree(document);
	const ordered = tree.order.filter((id) => ids.includes(id));
	const inserted = new Map<NodeId, number>();

	function copySubtree(id: NodeId, copies: Record<NodeId, DocumentNode>): NodeId {
		const copyId = createId();
		const children = (tree.children.get(id) ?? []).map((child) => copySubtree(child, copies));
		const node = structuredClone(document.nodes[id]);
		copies[copyId] = Array.isArray(node.children) ? { ...node, children } : node;
		return copyId;
	}

	return ordered.flatMap((id, rank) => {
		const parent = [...tree.children].find(([, children]) => children.includes(id));
		if (!parent) return [];
		const [parentId, siblings] = parent;
		const nodes: Record<NodeId, DocumentNode> = {};
		const nodeId = copySubtree(id, nodes);
		nodes[nodeId] = moveCopy(nodes[nodeId], document, rank);
		const added = inserted.get(parentId) ?? 0;
		inserted.set(parentId, added + 1);
		const index = siblings.indexOf(id) + 1 + added;
		return [{ type: 'insertNode', parentId, index, nodeId, nodes }];
	});
}
