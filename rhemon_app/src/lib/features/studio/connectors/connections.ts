// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import type {
	ConnectorBox,
	ConnectorGeometry
} from '#lib/features/documents/connector-geometry.ts';
import {
	layoutConnectors,
	locateConnectorBox,
	resolveConnector,
	type ConnectorSpace
} from '#lib/features/documents/connectors.ts';
import { mapLayoutContainers, type ResolvedLayout } from '#lib/features/documents/layout.ts';
import { MIN_FRAME_Z } from '#lib/features/documents/limits.ts';
import {
	applyTransaction,
	deleteNode,
	insertNode,
	type Operation
} from '#lib/features/documents/operations.ts';
import { buildDocumentTree, isPlaceable, type DocumentTree } from '#lib/features/documents/tree.ts';
import type {
	ArticleDocument,
	Breakpoint,
	ConnectorEnd,
	ConnectorNode,
	DocumentNode,
	NodeId
} from '#lib/features/documents/types.ts';
import type { Box } from '../canvas/geometry.ts';
import { listStackingOrder, placeLayers, readLayer, restackLayers } from '../canvas/layers.ts';
import { listScopeMembers } from '../canvas/scope.ts';

type NewConnector = Pick<ConnectorNode, 'from' | 'to' | 'stroke' | 'end'>;

interface Structure {
	document: ArticleDocument;
	tree: DocumentTree;
	containers: ReadonlyMap<NodeId, NodeId>;
}

interface Connection {
	id: NodeId;
	from: NodeId;
	to: NodeId;
}

export function isConnector(node: DocumentNode | undefined): node is ConnectorNode {
	return node?.type === 'connector';
}

export function listDrawnConnectors(
	document: ArticleDocument,
	tree: DocumentTree,
	breakpoint: Breakpoint,
	members: ReadonlySet<NodeId>
): ReadonlyMap<NodeId, ConnectorGeometry> {
	const drawn = new Map<NodeId, ConnectorGeometry>();
	for (const [id, layouts] of layoutConnectors(document, tree)) {
		const geometry = layouts[breakpoint];
		if (geometry && members.has(id)) drawn.set(id, geometry);
	}
	return drawn;
}

export function withConnectorBoxes(
	boxes: ReadonlyMap<NodeId, Box>,
	connectors: ReadonlyMap<NodeId, ConnectorGeometry>
): ReadonlyMap<NodeId, Box> {
	if (connectors.size === 0) return boxes;
	const combined = new Map(boxes);
	for (const [id, { bounds }] of connectors) combined.set(id, { ...bounds, rotation: 0 });
	return combined;
}

export function locateConnectable(
	space: ConnectorSpace,
	container: NodeId,
	members: ReadonlySet<NodeId>
): ReadonlyMap<NodeId, ConnectorBox> {
	const located = new Map<NodeId, ConnectorBox>();
	for (const id of members) {
		if (!isPlaceable(space.measurement.document.nodes[id])) continue;
		const box = locateConnectorBox(space, container, id);
		if (box) located.set(id, box);
	}
	return located;
}

function listConnections(document: ArticleDocument): Connection[] {
	return Object.entries(document.nodes).flatMap(([id, node]) => {
		const connector = resolveConnector(node);
		return connector ? [{ id, from: connector.from.node, to: connector.to.node }] : [];
	});
}

function collectSubtrees(tree: DocumentTree, ids: readonly NodeId[]): Set<NodeId> {
	const collected = new Set(ids);
	for (const id of collected) {
		for (const child of tree.children.get(id) ?? []) collected.add(child);
	}
	return collected;
}

export function deleteNodes(document: ArticleDocument, ids: readonly NodeId[]): Operation[] {
	const tree = buildDocumentTree(document);
	const nested = collectSubtrees(
		tree,
		ids.flatMap((id) => tree.children.get(id) ?? [])
	);
	const removed = collectSubtrees(tree, ids);
	const detached = listConnections(document).filter(
		({ id, from, to }) => !removed.has(id) && (removed.has(from) || removed.has(to))
	);
	return [...detached.map(({ id }) => id), ...ids.filter((id) => !nested.has(id))].map((id) =>
		deleteNode(id)
	);
}

export function listInnerConnectors(
	document: ArticleDocument,
	tree: DocumentTree,
	ids: readonly NodeId[]
): NodeId[] {
	const inside = collectSubtrees(tree, ids);
	return listConnections(document)
		.filter(({ id, from, to }) => !inside.has(id) && inside.has(from) && inside.has(to))
		.map(({ id }) => id);
}

function listContainers({ containers }: Structure, id: NodeId): NodeId[] {
	const enclosing: NodeId[] = [];
	for (let current = containers.get(id); current !== undefined; current = containers.get(current)) {
		enclosing.push(current);
	}
	return enclosing;
}

function findMember({ containers }: Structure, container: NodeId, id: NodeId): NodeId {
	let member = id;
	for (let outer = containers.get(id); outer !== undefined && outer !== container;) {
		member = outer;
		outer = containers.get(outer);
	}
	return member;
}

function findSpotAfter(
	{ document, tree }: Structure,
	id: NodeId
): { parentId: NodeId; index: number } | undefined {
	for (const [parentId, children] of tree.children) {
		if (!children.includes(id)) continue;
		return { parentId, index: (document.nodes[parentId].children as NodeId[]).indexOf(id) + 1 };
	}
	return undefined;
}

export function insertConnector(
	document: ArticleDocument,
	id: NodeId,
	connector: NewConnector,
	findLayout: (container: NodeId) => ResolvedLayout | undefined
): Operation[] {
	const tree = buildDocumentTree(document);
	const structure = { document, tree, containers: mapLayoutContainers(document, tree) };
	const ends = [connector.from.node, connector.to.node];
	const [first, second] = ends.map((end) => listContainers(structure, end));
	const container = first.find((candidate) => second.includes(candidate));
	const layout = container === undefined ? undefined : findLayout(container);
	if (container === undefined || !layout) return [];
	const members = ends.map((end) => findMember(structure, container, end));
	const spot = findSpotAfter(
		structure,
		members.toSorted((a, b) => tree.order.indexOf(a) - tree.order.indexOf(b))[1]
	);
	if (!spot) return [];
	const scope = listScopeMembers(structure.containers, container);
	const stacked = listStackingOrder(document, tree, layout, scope).filter((member) =>
		members.includes(member)
	);
	const direct = members.every((member, index) => member === ends[index]);
	const anchor = direct ? stacked[0] : stacked.at(-1)!;
	const placement = direct ? 'below' : 'above';
	const anchorLayer = readLayer(document.nodes[anchor], layout) ?? 0;
	const z = Math.max(anchorLayer + (direct ? -1 : 0), MIN_FRAME_Z);
	const node: ConnectorNode = { type: 'connector', ...connector, ...(z === 0 ? {} : { z }) };
	const insertion = insertNode(spot.parentId, spot.index, id, node);
	const { document: next } = applyTransaction(document, {
		label: m.studio_history_connect(),
		operations: [insertion]
	});
	const order = listStackingOrder(next, buildDocumentTree(next), layout, new Set([...scope, id]));
	const wanted = placeLayers(order, new Set([id]), anchor, placement);
	const settled = wanted.every((member, index) => member === order[index]);
	return settled ? [insertion] : [insertion, ...restackLayers(next, wanted, layout)];
}

export function remapConnector(
	node: ConnectorNode,
	copies: ReadonlyMap<NodeId, NodeId>
): ConnectorNode {
	const remap = (end: ConnectorEnd) => ({ ...end, node: copies.get(end.node) ?? end.node });
	return { ...node, from: remap(node.from), to: remap(node.to) };
}
