// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import { resolveConnector, resolveConnectorLayer } from '#lib/features/documents/connectors.ts';
import { BREAKPOINTS } from '#lib/features/documents/layout.ts';
import type { InsertNodeOperation } from '#lib/features/documents/operations.ts';
import { remintElementIds } from '#lib/features/documents/element-ids.ts';
import { countPathPoints, MAX_DOCUMENT_PATH_POINTS } from '#lib/features/documents/paths.ts';
import { buildDocumentTree, type DocumentTree } from '#lib/features/documents/tree.ts';
import type {
	ArticleDocument,
	Breakpoint,
	DocumentNode,
	Frames,
	NodeId
} from '#lib/features/documents/types.ts';
import { isConnector, remapConnector } from '../connectors/connections.ts';
import { isCopyableNode, withoutLock } from './copyable-node.ts';
import { findTopZ } from './transforms.ts';

const DUPLICATE_OFFSET = 16;

const SECTION_FIELDS: ReadonlySet<string> = new Set(['type', 'children']);

function isCopyableSection(node: DocumentNode): boolean {
	return Array.isArray(node.children) && Object.keys(node).every((key) => SECTION_FIELDS.has(key));
}

function isCopyableOwnNode(node: DocumentNode | undefined, opensSection: boolean): boolean {
	if (!node) return false;
	if (node.type === 'section') return isCopyableSection(node);
	if (node.type === 'heading' && !opensSection) return false;
	return isCopyableNode(node);
}

export function isCopyableSubtree(
	document: ArticleDocument,
	tree: DocumentTree,
	id: NodeId,
	opensSection = false
): boolean {
	const node = document.nodes[id];
	return (
		isCopyableOwnNode(node, opensSection) &&
		(tree.children.get(id) ?? []).every((child, index) =>
			isCopyableSubtree(document, tree, child, node.type === 'section' && index === 0)
		)
	);
}

function isCopyable(document: ArticleDocument, tree: DocumentTree, id: NodeId): boolean {
	return document.nodes[id]?.type !== 'section' && isCopyableSubtree(document, tree, id);
}

export function countCopiedPoints(
	document: ArticleDocument,
	tree: DocumentTree,
	id: NodeId
): number {
	const { points } = document.nodes[id];
	const own = Array.isArray(points) ? points.length : 0;
	return (tree.children.get(id) ?? []).reduce(
		(count, child) => count + countCopiedPoints(document, tree, child),
		own
	);
}

export function describeDuplicateBlocker(
	document: ArticleDocument,
	ids: readonly NodeId[]
): string | undefined {
	if (ids.length === 0) return m.studio_command_zoom_to_selection_reason();
	const tree = buildDocumentTree(document);
	const elements = ids.filter((id) => !isConnector(document.nodes[id]));
	if (elements.length === 0) return m.studio_blocker_duplicate_connector();
	if (!ids.every((id) => isCopyable(document, tree, id))) {
		return m.studio_blocker_duplicate_unsupported();
	}
	const added = ids.reduce((count, id) => count + countCopiedPoints(document, tree, id), 0);
	return added > 0 && countPathPoints(document) + added > MAX_DOCUMENT_PATH_POINTS
		? m.studio_blocker_point_limit()
		: undefined;
}

function rankByLayer(
	document: ArticleDocument,
	ids: readonly NodeId[],
	breakpoint: Breakpoint
): ReadonlyMap<NodeId, number> {
	const readLayer = (id: NodeId) => {
		const node = document.nodes[id];
		if (isConnector(node)) return resolveConnectorLayer(node);
		return (node.frames as Frames | undefined)?.[breakpoint]?.z ?? 0;
	};
	const sorted = [...ids].sort((a, b) => readLayer(a) - readLayer(b));
	return new Map(sorted.map((id, rank) => [id, rank]));
}

function moveCopy(
	node: DocumentNode,
	document: ArticleDocument,
	readRank: (breakpoint: Breakpoint) => number
): DocumentNode {
	if (isConnector(node)) {
		const layers = BREAKPOINTS.map(
			(breakpoint) => findTopZ(document, breakpoint) + 1 + readRank(breakpoint)
		);
		return { ...node, z: Math.max(...layers) };
	}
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
			z: findTopZ(document, breakpoint) + 1 + readRank(breakpoint)
		};
	}
	return { ...node, frames: moved };
}

function assignCopyIds(
	document: ArticleDocument,
	tree: DocumentTree,
	ids: readonly NodeId[],
	createId: () => NodeId
): Map<NodeId, NodeId> {
	const copies = new Map<NodeId, NodeId>();
	const connectors: NodeId[] = [];
	const collect = (id: NodeId) => {
		if (isConnector(document.nodes[id])) connectors.push(id);
		else copies.set(id, createId());
		for (const child of tree.children.get(id) ?? []) collect(child);
	};
	ids.forEach(collect);
	for (const id of connectors) {
		const connector = resolveConnector(document.nodes[id]);
		if (connector && copies.has(connector.from.node) && copies.has(connector.to.node)) {
			copies.set(id, createId());
		}
	}
	return copies;
}

export interface SubtreeCopies {
	readonly copyIds: ReadonlyMap<NodeId, NodeId>;
	copy: (id: NodeId) => { nodeId: NodeId; nodes: Record<NodeId, DocumentNode> } | undefined;
}

export function prepareSubtreeCopies(
	document: ArticleDocument,
	tree: DocumentTree,
	roots: readonly NodeId[],
	createId: () => NodeId
): SubtreeCopies {
	const copyIds = assignCopyIds(document, tree, roots, createId);

	function copySubtree(id: NodeId, copies: Record<NodeId, DocumentNode>): NodeId[] {
		const copyId = copyIds.get(id);
		if (copyId === undefined) return [];
		const children = (tree.children.get(id) ?? []).flatMap((child) => copySubtree(child, copies));
		const original = remintElementIds(structuredClone(withoutLock(document.nodes[id])), createId);
		const node = isConnector(original) ? remapConnector(original, copyIds) : original;
		copies[copyId] = Array.isArray(node.children) ? { ...node, children } : node;
		return [copyId];
	}

	return {
		copyIds,
		copy: (id) => {
			const nodes: Record<NodeId, DocumentNode> = {};
			const [nodeId] = copySubtree(id, nodes);
			return nodeId === undefined ? undefined : { nodeId, nodes };
		}
	};
}

export function duplicateNodes(
	document: ArticleDocument,
	ids: readonly NodeId[],
	createId: () => NodeId
): InsertNodeOperation[] {
	const tree = buildDocumentTree(document);
	const ordered = tree.order.filter((id) => ids.includes(id));
	const ranks = new Map(
		BREAKPOINTS.map((breakpoint) => [breakpoint, rankByLayer(document, ordered, breakpoint)])
	);
	const inserted = new Map<NodeId, number>();
	const copies = prepareSubtreeCopies(document, tree, ordered, createId);

	return ordered.flatMap((id) => {
		const parent = [...tree.children].find(([, children]) => children.includes(id));
		if (!parent) return [];
		const [parentId, siblings] = parent;
		const copied = copies.copy(id);
		if (!copied) return [];
		const { nodeId, nodes } = copied;
		nodes[nodeId] = moveCopy(
			nodes[nodeId],
			document,
			(breakpoint) => ranks.get(breakpoint)?.get(id) ?? 0
		);
		const added = inserted.get(parentId) ?? 0;
		inserted.set(parentId, added + 1);
		const index = siblings.indexOf(id) + 1 + added;
		return [{ type: 'insertNode', parentId, index, nodeId, nodes }];
	});
}
