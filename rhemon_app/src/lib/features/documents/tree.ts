// SPDX-License-Identifier: AGPL-3.0-only

import type {
	ArticleDocument,
	DocumentNode,
	KnownNode,
	KnownNodeType,
	NodeId,
	PlaceableNode
} from './types.ts';

const KNOWN_NODE_TYPES: ReadonlySet<string> = new Set<KnownNodeType>([
	'article',
	'profile',
	'section',
	'group',
	'heading',
	'text',
	'figure',
	'facts',
	'shape',
	'path',
	'table',
	'chart',
	'formula',
	'connector',
	'redacted'
]);

const UNPLACED_NODE_TYPES: ReadonlySet<string> = new Set<KnownNodeType>([
	'article',
	'profile',
	'section',
	'connector'
]);

export interface DocumentTree {
	root: NodeId | undefined;
	children: ReadonlyMap<NodeId, readonly NodeId[]>;
	order: readonly NodeId[];
}

export function isKnownNode(node: DocumentNode): node is KnownNode {
	return KNOWN_NODE_TYPES.has(node.type);
}

export function isDecorative(node: DocumentNode): boolean {
	if (node.type === 'shape') return true;
	return (node.type === 'path' || node.type === 'connector') && !node.alt;
}

export function isPlaceable(node: DocumentNode): node is PlaceableNode {
	return isKnownNode(node) && !UNPLACED_NODE_TYPES.has(node.type);
}

function hasNode(document: ArticleDocument, id: NodeId): boolean {
	if (!Object.hasOwn(document.nodes, id)) return false;
	const node: unknown = document.nodes[id];
	return (
		typeof node === 'object' && node !== null && typeof (node as DocumentNode).type === 'string'
	);
}

function listChildIds(node: DocumentNode): string[] {
	const children: unknown = node.children;
	if (!Array.isArray(children)) return [];
	return children.filter((child): child is string => typeof child === 'string');
}

export function buildDocumentTree(document: ArticleDocument): DocumentTree {
	const children = new Map<NodeId, NodeId[]>();
	const order: NodeId[] = [];
	const claimed = new Set<NodeId>();

	function claimChildren(node: DocumentNode): NodeId[] {
		const claimedChildren: NodeId[] = [];
		for (const childId of listChildIds(node)) {
			if (claimed.has(childId) || !hasNode(document, childId)) continue;
			claimed.add(childId);
			claimedChildren.push(childId);
		}
		return claimedChildren;
	}

	function visit(id: NodeId) {
		order.push(id);
		const childIds = claimChildren(document.nodes[id]);
		children.set(id, childIds);
		for (const childId of childIds) visit(childId);
	}

	const root = hasNode(document, document.root) ? document.root : undefined;
	if (root !== undefined) {
		claimed.add(root);
		visit(root);
	}
	return { root, children, order };
}

export function listReadingOrder(document: ArticleDocument, tree: DocumentTree): NodeId[] {
	return tree.order.filter((id) => !isDecorative(document.nodes[id]));
}
