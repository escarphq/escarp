// SPDX-License-Identifier: AGPL-3.0-only

import { baseKeymap, toggleMark } from 'prosemirror-commands';
import { history, redo, undo } from 'prosemirror-history';
import { keymap } from 'prosemirror-keymap';
import { EditorState, Plugin, Selection, type Command } from 'prosemirror-state';
import { EditorView } from 'prosemirror-view';
import {
	exitEmptyListItem,
	findLinkHref,
	liftListItemAtStart,
	setLink,
	toggleList,
	type ListKind
} from '#lib/features/studio/text/commands.ts';
import { MAX_COMMENT_CHARACTERS, isWebLink, type CommentBlock } from './body.ts';
import {
	commentSchema,
	createCommentDocument,
	readCommentDocument,
	sanitizePastedComment,
	type CommentMarkName
} from './comment-document.ts';

const HARD_CHARACTER_LIMIT = MAX_COMMENT_CHARACTERS * 2;

export interface CommentEditorOptions {
	mount: HTMLElement;
	initial: readonly CommentBlock[];
	label: string;
	describedBy: string;
	onchange: (blocks: CommentBlock[]) => void;
	onsubmit: () => void;
	onrefused: () => void;
}

export class CommentEditor {
	state = $state.raw<EditorState>() as EditorState;
	linkDraft = $state<string | undefined>();
	readonly view: EditorView;

	constructor(options: CommentEditorOptions) {
		const submit: Command = () => {
			options.onsubmit();
			return true;
		};
		const requestLink: Command = () => {
			this.requestLink();
			return true;
		};
		this.state = EditorState.create({
			doc: createCommentDocument(options.initial),
			plugins: [
				new Plugin({
					filterTransaction: (transaction) => {
						if (!transaction.docChanged) return true;
						const accepted = transaction.doc.textContent.length <= HARD_CHARACTER_LIMIT;
						if (!accepted) options.onrefused();
						return accepted;
					}
				}),
				history(),
				keymap({
					'Mod-z': undo,
					'Mod-Shift-z': redo,
					'Mod-y': redo,
					'Mod-Enter': submit,
					'Mod-k': requestLink,
					'Mod-b': toggleMark(commentSchema.marks.strong),
					'Mod-i': toggleMark(commentSchema.marks.emphasis),
					'Mod-e': toggleMark(commentSchema.marks.code),
					'Mod-Shift-7': toggleList('numbered'),
					'Mod-Shift-8': toggleList('bulleted'),
					Enter: exitEmptyListItem,
					Backspace: liftListItemAtStart,
					'Shift-Enter': () => true
				}),
				keymap(baseKeymap)
			]
		});
		this.view = new EditorView(
			{ mount: options.mount },
			{
				state: this.state,
				attributes: {
					role: 'textbox',
					'aria-multiline': 'true',
					'aria-label': options.label,
					'aria-describedby': options.describedBy
				},
				transformPasted: sanitizePastedComment,
				dispatchTransaction: (transaction) => {
					this.state = this.state.apply(transaction);
					this.view.updateState(this.state);
					if (transaction.docChanged) options.onchange(readCommentDocument(this.state.doc));
				}
			}
		);
	}

	run(command: Command): void {
		command(this.state, this.view.dispatch, this.view);
		this.view.focus();
	}

	toggleMark(mark: CommentMarkName): void {
		this.run(toggleMark(commentSchema.marks[mark]));
	}

	toggleList(kind: ListKind): void {
		this.run(toggleList(kind));
	}

	requestLink(): void {
		const current = findLinkHref(this.state);
		if (this.state.selection.empty && current === undefined) return;
		this.linkDraft = current ?? '';
	}

	applyLink(address: string): boolean {
		const href = address.trim();
		if (href !== '' && !isWebLink(href)) return false;
		this.run(setLink(href === '' ? undefined : href));
		this.linkDraft = undefined;
		return true;
	}

	closeLink(): void {
		this.linkDraft = undefined;
		this.view.focus();
	}

	focusEnd(): void {
		this.view.dispatch(this.state.tr.setSelection(Selection.atEnd(this.state.doc)));
		this.view.focus();
	}

	destroy(): void {
		this.view.destroy();
	}
}
