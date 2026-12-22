// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import { createConnectorSpace, resolveConnector } from '#lib/features/documents/connectors.ts';
import { resolveLayout } from '#lib/features/documents/layout.ts';
import {
	setNodeField,
	type Operation,
	type Transaction
} from '#lib/features/documents/operations.ts';
import { isPlaceable } from '#lib/features/documents/tree.ts';
import type {
	ArticleDocument,
	ConnectorEnd,
	ConnectorMarker,
	ConnectorNode,
	ConnectorRoute,
	ConnectorSide,
	ConnectorStroke,
	NodeId
} from '#lib/features/documents/types.ts';
import type { CanvasEditor } from '../canvas/canvas-editor.svelte.ts';
import type { CommitOptions } from '../core/document-store.svelte.ts';
import { insertConnector, isConnector, locateConnectable } from './connections.ts';
import { DEFAULT_INK } from '../style/default-colors.ts';

export type ConnectorEndName = 'from' | 'to';
export type ConnectorMarkerField = 'start' | 'end';

export interface ConnectorStore {
	readonly document: ArticleDocument;
	commit: (transaction: Transaction, options?: CommitOptions) => boolean;
	preview: (transaction: Transaction) => boolean;
	cancelPreview: () => void;
}

type ConnectorChange = Partial<ConnectorNode>;

export const DEFAULT_CONNECTOR_STROKE: ConnectorStroke = { color: DEFAULT_INK, width: 2 };
export const DEFAULT_END_MARKER: ConnectorMarker = 'arrow';
const CONNECTED_COUNT = 2;

export function connectNodes(editor: CanvasEditor, from: ConnectorEnd, to: ConnectorEnd): boolean {
	const id = generateUuidV7();
	const operations = insertConnector(
		editor.document,
		id,
		{ from, to, stroke: DEFAULT_CONNECTOR_STROKE, end: DEFAULT_END_MARKER },
		(container) => resolveLayout(editor.document.nodes[container], editor.breakpoint)
	);
	if (operations.length === 0) return false;
	if (!editor.store.commit({ label: m.studio_history_connect(), operations })) return false;
	editor.selection.replace([id]);
	return true;
}

export function describeConnectBlocker(editor: CanvasEditor): string | undefined {
	if (editor.readerPreview || !editor.editable) return m.studio_blocker_connect_layout();
	const ids = editor.selectedIds;
	const connectable =
		ids.length === CONNECTED_COUNT && ids.every((id) => isPlaceable(editor.document.nodes[id]));
	return connectable ? undefined : m.studio_blocker_connect_selection();
}

export function connectSelection(editor: CanvasEditor) {
	if (describeConnectBlocker(editor) !== undefined) return;
	const [from, to] = editor.selectedIds;
	connectNodes(editor, { node: from }, { node: to });
}

function changeConnectors(
	document: ArticleDocument,
	ids: readonly NodeId[],
	change: (node: ConnectorNode) => ConnectorChange
): Operation[] {
	return ids.flatMap((id) => {
		const node = document.nodes[id];
		if (!isConnector(node)) return [];
		return Object.entries(change(node))
			.filter(([field, value]) => value !== node[field])
			.map(([field, value]) => setNodeField(id, field, value));
	});
}

export function changeStrokes(
	document: ArticleDocument,
	strokes: ReadonlyMap<NodeId, Partial<ConnectorStroke>>
): Transaction {
	const operations = [...strokes].flatMap(([id, change]) =>
		changeConnectors(document, [id], (node) => {
			const stroke = { ...node.stroke, ...change };
			if (stroke.line === undefined) delete stroke.line;
			return { stroke };
		})
	);
	return { label: m.studio_history_change_stroke(), operations };
}

export function changeRoute(
	document: ArticleDocument,
	ids: readonly NodeId[],
	route: ConnectorRoute | undefined
): Transaction {
	return {
		label: m.studio_history_change_connector_route(),
		operations: changeConnectors(document, ids, () => ({ route }))
	};
}

export function changeMarker(
	document: ArticleDocument,
	ids: readonly NodeId[],
	field: ConnectorMarkerField,
	marker: ConnectorMarker | undefined
): Transaction {
	return {
		label: m.studio_history_change_connector_marker(),
		operations: changeConnectors(document, ids, () => ({ [field]: marker }))
	};
}

function withSide(end: ConnectorEnd, side: ConnectorSide | undefined): ConnectorEnd {
	const next = { ...end, side };
	if (side === undefined) delete next.side;
	return next;
}

export function changeSide(
	document: ArticleDocument,
	ids: readonly NodeId[],
	end: ConnectorEndName,
	side: ConnectorSide | undefined
): Transaction {
	return {
		label: m.studio_history_change_connector_side(),
		operations: changeConnectors(document, ids, (node) =>
			node[end].side === side ? {} : { [end]: withSide(node[end], side) }
		)
	};
}

export function reattachConnector(
	document: ArticleDocument,
	id: NodeId,
	end: ConnectorEndName,
	target: { id: NodeId; side?: ConnectorSide }
): Transaction {
	return {
		label: m.studio_history_reattach_connector(),
		operations: changeConnectors(document, [id], (node) =>
			node[end].node === target.id && node[end].side === target.side
				? {}
				: { [end]: withSide({ ...node[end], node: target.id }, target.side) }
		)
	};
}

export function listEndTargets(editor: CanvasEditor, id: NodeId, end: ConnectorEndName): NodeId[] {
	const connector = resolveConnector(editor.document.nodes[id]);
	if (!connector) return [];
	const { document, tree, breakpoint, containers, scope, members } = editor;
	const space = createConnectorSpace(document, tree, breakpoint, containers);
	const connectable = locateConnectable(space, scope, members);
	const opposite = connector[end === 'from' ? 'to' : 'from'].node;
	return tree.order.filter(
		(candidate) =>
			candidate === connector[end].node ||
			(candidate !== opposite && candidate !== id && connectable.has(candidate))
	);
}

export function swapDirection(document: ArticleDocument, ids: readonly NodeId[]): Transaction {
	return {
		label: m.studio_history_swap_connector(),
		operations: changeConnectors(document, ids, ({ from, to }) => ({ from: to, to: from }))
	};
}

export function changeConnectorAlt(
	document: ArticleDocument,
	id: NodeId,
	alt: string
): Transaction {
	return {
		label: m.studio_history_change_alt(),
		operations: changeConnectors(document, [id], () => ({ alt: alt === '' ? undefined : alt }))
	};
}
