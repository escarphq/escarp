// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import type { NodeId } from '#lib/features/documents/types.ts';
import { insertShape } from '../../canvas/actions.ts';
import type { CanvasEditor } from '../../canvas/canvas-editor.svelte.ts';
import type { Point } from '../../canvas/geometry.ts';
import { placeInsertion, type Insertion, type InsertionTarget } from '../../canvas/placement.ts';
import { insertLine } from '../../drawing/path-actions.ts';
import type { StudioSession } from '../../session/studio-session.svelte.ts';
import { createTextInsertion } from './blueprints.ts';
import type { LibraryItem } from './library.ts';

const TEXT_TOOL_WIDTH = 320;
const TEXT_TOOL_HEIGHT = 32;

export function findUnavailableReason(
	session: StudioSession,
	item: LibraryItem
): string | undefined {
	const { action } = item;
	switch (action.kind) {
		case 'unavailable':
			return action.reason;
		case 'shape':
		case 'connector':
		case 'line':
			return session.editor.editable ? undefined : session.freeLayoutReason();
		case 'media':
		case 'content':
			return session.editor.tree.root === undefined
				? m.studio_insert_missing_article_reason()
				: undefined;
	}
}

function revealFrame(editor: CanvasEditor, id: NodeId) {
	const frame = editor.frameOf(id);
	if (!frame) return;
	const top = editor.toScreen({ x: frame.x, y: frame.y }).y;
	const bottom = editor.toScreen({ x: frame.x, y: frame.y + frame.height }).y;
	const { viewport } = editor;
	if (top >= 0 && bottom <= viewport.height) return;
	viewport.panBy(0, viewport.height / 2 - (top + bottom) / 2);
}

function insertContent(
	editor: CanvasEditor,
	insertion: Insertion,
	target?: InsertionTarget
): NodeId | undefined {
	const transaction = placeInsertion(editor.document, insertion, target);
	if (transaction.operations.length === 0) return undefined;
	if (!editor.store.commit(transaction)) return undefined;
	const [first] = insertion.placed;
	if (!first) return undefined;
	editor.selection.replace([first.id]);
	revealFrame(editor, first.id);
	return first.id;
}

export function insertTextAt(session: StudioSession, point: Point) {
	const { editor } = session;
	const root = editor.tree.root;
	if (root === undefined) return;
	const area = { x: point.x, y: point.y, width: TEXT_TOOL_WIDTH, height: TEXT_TOOL_HEIGHT };
	const target = { containerId: root, position: { breakpoint: editor.breakpoint, area } };
	const id = insertContent(editor, createTextInsertion(generateUuidV7), target);
	if (id !== undefined) session.startTextEdit(id);
}

export function insertLibraryItem(session: StudioSession, item: LibraryItem) {
	if (findUnavailableReason(session, item)) return;
	const { action } = item;
	if (action.kind === 'media') session.openMediaLibrary();
	else if (action.kind === 'connector') {
		session.setTool('connector');
		session.focusCanvas();
	} else if (action.kind === 'shape') insertShape(session.editor, action.shape);
	else if (action.kind === 'line') insertLine(session.editor);
	else if (action.kind === 'content') {
		const id = insertContent(session.editor, action.create(generateUuidV7));
		if (id === undefined) return;
		if (action.startsEditing) session.startEditing(id);
		else if (action.opensContent) session.showContent(id);
	}
}
