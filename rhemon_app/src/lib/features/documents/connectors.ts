// SPDX-License-Identifier: AGPL-3.0-only

import {
	CANVAS_PLACEMENT,
	measureBoxHeight,
	placeCenter,
	placeContent,
	startMeasurement,
	type Measurement
} from './canvas-height.ts';
import { resolveColor } from './colors.ts';
import {
	CONNECTOR_SIDES,
	routeConnector,
	type ConnectorBox,
	type ConnectorGeometry,
	type ConnectorLine
} from './connector-geometry.ts';
import { BREAKPOINTS, mapLayoutContainers, resolveFrame, resolveLayout } from './layout.ts';
import { MAX_FRAME_Z, MIN_FRAME_Z } from './limits.ts';
import { isShapeKind } from './shapes.ts';
import { buildDocumentTree, isPlaceable, type DocumentTree } from './tree.ts';
import type {
	ArticleDocument,
	Breakpoint,
	ConnectorMarker,
	ConnectorSide,
	DocumentNode,
	LineStyle,
	NodeId
} from './types.ts';

export const MAX_CONNECTOR_WIDTH = 200;
export const CONNECTOR_MARKERS: readonly ConnectorMarker[] = [
	'arrow',
	'triangle',
	'circle',
	'diamond',
	'bar'
];

export interface ResolvedConnectorEnd {
	node: NodeId;
	side?: ConnectorSide;
}

export interface ResolvedConnectorStroke {
	color: string;
	width: number;
	line?: LineStyle;
}

export interface ResolvedConnector extends Omit<ConnectorLine, 'width'> {
	from: ResolvedConnectorEnd;
	to: ResolvedConnectorEnd;
	stroke: ResolvedConnectorStroke;
}

export type ConnectorLayouts = Partial<Record<Breakpoint, ConnectorGeometry>>;

export interface ConnectorSpace {
	measurement: Measurement;
	containers: ReadonlyMap<NodeId, NodeId>;
}

const NO_CONNECTORS: ReadonlyMap<NodeId, ConnectorLayouts> = new Map();

const laidOutDocuments = new WeakMap<ArticleDocument, ReadonlyMap<NodeId, ConnectorLayouts>>();

function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === 'object' && value !== null;
}

function findKnown<Value extends string>(
	known: readonly Value[],
	value: unknown
): Value | undefined {
	return known.find((candidate) => candidate === value);
}

function resolveEnd(end: unknown): ResolvedConnectorEnd | undefined {
	if (!isRecord(end) || typeof end.node !== 'string') return undefined;
	return { node: end.node, side: findKnown(CONNECTOR_SIDES, end.side) };
}

function resolveConnectorStroke(stroke: unknown): ResolvedConnectorStroke | undefined {
	if (!isRecord(stroke)) return undefined;
	const color = resolveColor(stroke.color);
	const { width } = stroke;
	if (color === undefined || typeof width !== 'number') return undefined;
	if (!(width > 0) || width > MAX_CONNECTOR_WIDTH) return undefined;
	return { color, width, line: findKnown(['dashed', 'dotted'], stroke.line) };
}

export function resolveConnector(node: DocumentNode | undefined): ResolvedConnector | undefined {
	if (node?.type !== 'connector') return undefined;
	const from = resolveEnd(node.from);
	const to = resolveEnd(node.to);
	const stroke = resolveConnectorStroke(node.stroke);
	if (!from || !to || !stroke || from.node === to.node) return undefined;
	return {
		from,
		to,
		stroke,
		route: findKnown(['elbow', 'curve'], node.route) ?? 'straight',
		start: findKnown(CONNECTOR_MARKERS, node.start),
		end: findKnown(CONNECTOR_MARKERS, node.end)
	};
}

export function resolveConnectorLayer(node: DocumentNode): number {
	const { z } = node;
	if (typeof z !== 'number' || !Number.isFinite(z)) return 0;
	return Math.min(Math.max(Math.round(z), MIN_FRAME_Z), MAX_FRAME_Z);
}

export function createConnectorSpace(
	document: ArticleDocument,
	tree: DocumentTree,
	breakpoint: Breakpoint,
	containers: ReadonlyMap<NodeId, NodeId> = mapLayoutContainers(document, tree)
): ConnectorSpace {
	return { measurement: startMeasurement(document, tree, breakpoint), containers };
}

function listEnclosingNodes(
	containers: ReadonlyMap<NodeId, NodeId>,
	container: NodeId,
	id: NodeId
): NodeId[] | undefined {
	const enclosing = [id];
	for (let current = containers.get(id); current !== container;) {
		if (current === undefined) return undefined;
		enclosing.unshift(current);
		current = containers.get(current);
	}
	return enclosing;
}

export function locateConnectorBox(
	{ measurement, containers }: ConnectorSpace,
	container: NodeId,
	id: NodeId
): ConnectorBox | undefined {
	const { document, breakpoint } = measurement;
	const enclosing = listEnclosingNodes(containers, container, id);
	if (!enclosing) return undefined;
	let placement = CANVAS_PLACEMENT;
	let layout = resolveLayout(document.nodes[container], breakpoint);
	for (const current of enclosing) {
		const node = document.nodes[current];
		const frame = layout && isPlaceable(node) ? resolveFrame(node.frames, layout) : undefined;
		if (!frame) return undefined;
		const height = measureBoxHeight(measurement, { id: current, node, frame });
		const center = placeCenter(placement, frame, height);
		if (current === id) {
			return {
				center: { x: center.x, y: center.y },
				width: frame.width * center.scale,
				height: height * center.scale,
				rotation: center.rotation,
				shape: node.type === 'shape' && isShapeKind(node.shape) ? node.shape : undefined
			};
		}
		layout = resolveLayout(node, breakpoint);
		if (layout) placement = placeContent(center, frame, height, layout);
	}
	return undefined;
}

function layoutConnector(space: ConnectorSpace, id: NodeId): ConnectorGeometry | undefined {
	const connector = resolveConnector(space.measurement.document.nodes[id]);
	const container = space.containers.get(id);
	if (!connector || container === undefined) return undefined;
	const from = locateConnectorBox(space, container, connector.from.node);
	const to = locateConnectorBox(space, container, connector.to.node);
	if (!from || !to) return undefined;
	return routeConnector(
		{ box: from, side: connector.from.side },
		{ box: to, side: connector.to.side },
		{ ...connector, width: connector.stroke.width }
	);
}

export function layoutConnectors(
	document: ArticleDocument,
	knownTree?: DocumentTree
): ReadonlyMap<NodeId, ConnectorLayouts> {
	const known = laidOutDocuments.get(document);
	if (known) return known;
	const tree = knownTree ?? buildDocumentTree(document);
	const ids = tree.order.filter((id) => document.nodes[id].type === 'connector');
	if (ids.length === 0) return NO_CONNECTORS;
	const containers = mapLayoutContainers(document, tree);
	const connectors = new Map<NodeId, ConnectorLayouts>();
	for (const breakpoint of BREAKPOINTS) {
		const space = createConnectorSpace(document, tree, breakpoint, containers);
		for (const id of ids) {
			const geometry = layoutConnector(space, id);
			if (geometry) connectors.set(id, { ...connectors.get(id), [breakpoint]: geometry });
		}
	}
	laidOutDocuments.set(document, connectors);
	return connectors;
}
