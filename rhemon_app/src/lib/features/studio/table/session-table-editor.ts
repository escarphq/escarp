// SPDX-License-Identifier: AGPL-3.0-only

import type { NodeId } from '#lib/features/documents/types.ts';
import type { Point } from '../canvas/geometry.ts';
import type { StudioSession } from '../session/studio-session.svelte.ts';
import { openTextEditor } from '../text/session-editor.ts';
import { TableEditor, type CellTextHost } from './table-editor.svelte.ts';

function createSessionCellText(session: StudioSession, id: NodeId): CellTextHost {
	const { editor } = session;
	return {
		get request() {
			const { textEdit } = editor;
			return textEdit?.id === id && textEdit.elementId !== undefined ? textEdit : undefined;
		},
		start: (elementId, place) => {
			session.finishTextEdit();
			session.textNotice = undefined;
			editor.textEdit = { id, elementId, point: undefined, ...place };
		},
		finish: () => session.finishTextEdit(),
		open: (request, mount, returnFocus, options) =>
			openTextEditor(session, request, mount, returnFocus, {
				...options,
				onEditCitation: () => session.sources.openCitation()
			}),
		listIdentities: () => session.listDocumentIdentities()
	};
}

export function createSessionTableEditor(
	session: StudioSession,
	id: NodeId,
	start?: Point
): TableEditor {
	const text = createSessionCellText(session, id);
	return new TableEditor({ id, store: session.editor.store, text, start });
}

export function resolveTableEditor(session: StudioSession, id: NodeId): TableEditor {
	const active = session.tableEditor;
	return active?.id === id ? active : createSessionTableEditor(session, id);
}
