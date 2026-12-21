// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import { insertNode, setNodeField, type Transaction } from '#lib/features/documents/operations.ts';
import { resolvePath } from '#lib/features/documents/paths.ts';
import type { NodeId, PathNode, Stroke } from '#lib/features/documents/types.ts';
import type { CanvasEditor } from '../canvas/canvas-editor.svelte.ts';
import { createPathNode, DEFAULT_STROKE, replacePathPoints } from './path-nodes.ts';

const LINE_LENGTH = 320;

export function findPathNode(editor: CanvasEditor, id: NodeId): PathNode | undefined {
	const node = editor.document.nodes[id];
	return node?.type === 'path' && resolvePath(node) ? (node as PathNode) : undefined;
}

export function insertLine(editor: CanvasEditor) {
	if (!editor.editable) return;
	const document = editor.store.committedDocument;
	const { scope, viewport } = editor;
	const center = editor.toDesign(viewport.center());
	const children: unknown = document.nodes[scope].children;
	const node = createPathNode(
		document,
		scope,
		editor.breakpoint,
		[
			{ x: center.x - LINE_LENGTH / 2, y: center.y },
			{ x: center.x + LINE_LENGTH / 2, y: center.y }
		],
		false,
		{ stroke: DEFAULT_STROKE, fill: undefined }
	);
	const id = generateUuidV7();
	const index = Array.isArray(children) ? children.length : 0;
	const accepted = editor.store.commit({
		label: m.studio_history_insert_line(),
		operations: [insertNode(scope, index, id, node)]
	});
	if (accepted) editor.selection.replace([id]);
}

export function changePathFills(
	editor: CanvasEditor,
	fills: ReadonlyMap<NodeId, string | undefined>
): Transaction {
	const operations = [...fills].flatMap(([id, fill]) =>
		findPathNode(editor, id)?.closed === true ? [setNodeField(id, 'fill', fill)] : []
	);
	return { label: m.studio_history_change_fill(), operations };
}

export function changePathStrokes(
	editor: CanvasEditor,
	strokes: ReadonlyMap<NodeId, Stroke | undefined>
): Transaction {
	const operations = [...strokes].flatMap(([id, stroke]) => {
		const node = findPathNode(editor, id);
		if (!node) return [];
		return [setNodeField(id, 'stroke', stroke && { ...node.stroke, ...stroke })];
	});
	return { label: m.studio_history_change_stroke(), operations };
}

export function setPathsClosed(editor: CanvasEditor, ids: readonly NodeId[], closed: boolean) {
	const operations = ids.flatMap((id) => {
		const node = findPathNode(editor, id);
		if (!node || (node.closed === true) === closed) return [];
		return replacePathPoints(id, node, node.points, closed);
	});
	editor.store.commit({
		label: closed ? m.studio_history_close_path() : m.studio_history_open_path(),
		operations
	});
}

export function setPathAlt(editor: CanvasEditor, id: NodeId, alt: string) {
	const node = findPathNode(editor, id);
	if (!node || (node.alt ?? '') === alt) return;
	editor.store.commit({
		label: m.studio_history_change_alt(),
		operations: [setNodeField(id, 'alt', alt === '' ? undefined : alt)]
	});
}
