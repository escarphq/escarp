// SPDX-License-Identifier: AGPL-3.0-only

import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import type { NodeId } from '#lib/features/documents/types.ts';
import { insertShape } from '../../canvas/actions.ts';
import type { CanvasEditor } from '../../canvas/canvas-editor.svelte.ts';
import { placeInsertion, type Insertion } from '../../canvas/placement.ts';
import type { StudioSession } from '../../session/studio-session.svelte.ts';
import type { LibraryItem } from './library.ts';

const MISSING_ARTICLE_REASON = 'This document has no article to insert into.';

export function findUnavailableReason(
	session: StudioSession,
	item: LibraryItem
): string | undefined {
	const { action } = item;
	switch (action.kind) {
		case 'unavailable':
			return action.reason;
		case 'shape':
			return session.editor.editable ? undefined : session.freeLayoutReason();
		case 'media':
		case 'content':
			return session.editor.tree.root === undefined ? MISSING_ARTICLE_REASON : undefined;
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

function insertContent(editor: CanvasEditor, insertion: Insertion) {
	const transaction = placeInsertion(editor.document, insertion);
	if (transaction.operations.length === 0) return;
	if (!editor.store.commit(transaction)) return;
	const [first] = insertion.placed;
	if (!first) return;
	editor.selection.replace([first.id]);
	revealFrame(editor, first.id);
}

export function insertLibraryItem(session: StudioSession, item: LibraryItem) {
	if (findUnavailableReason(session, item)) return;
	const { action } = item;
	if (action.kind === 'media') session.openMediaLibrary();
	else if (action.kind === 'shape') insertShape(session.editor, action.shape);
	else if (action.kind === 'content') insertContent(session.editor, action.create(generateUuidV7));
}
