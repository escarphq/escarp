// SPDX-License-Identifier: AGPL-3.0-only

import type { Command } from 'prosemirror-state';
import type { TextEditor } from '#lib/features/studio/text/text-editor.svelte.ts';
import { findLinkHref, setLink } from '#lib/features/studio/text/commands.ts';

export function needsLinkText(editor: TextEditor): boolean {
	return editor.state.selection.empty && findLinkHref(editor.state) === undefined;
}

function insertLinkedText(href: string, text: string): Command {
	return (state, dispatch) => {
		const { schema, selection } = state;
		const linked = schema.text(text, [
			...(state.storedMarks ?? selection.$from.marks()),
			schema.marks.link.create({ href })
		]);
		dispatch?.(state.tr.insert(selection.from, linked).scrollIntoView());
		return true;
	};
}

export function applyLink(editor: TextEditor, href: string, text: string) {
	editor.run(needsLinkText(editor) ? insertLinkedText(href, text) : setLink(href));
	editor.closeLink();
}

export function removeLink(editor: TextEditor) {
	editor.run(setLink(undefined));
	editor.closeLink();
}
