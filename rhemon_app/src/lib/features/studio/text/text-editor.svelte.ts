// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import { baseKeymap, chainCommands, toggleMark } from 'prosemirror-commands';
import { history, redo, undo } from 'prosemirror-history';
import { keymap } from 'prosemirror-keymap';
import type { Node as EditorNode, Schema } from 'prosemirror-model';
import {
	AllSelection,
	EditorState,
	NodeSelection,
	Plugin,
	Selection,
	TextSelection,
	type Command
} from 'prosemirror-state';
import { EditorView } from 'prosemirror-view';
import type { FactPart } from '#lib/features/documents/facts.ts';
import type { FactEntry, Inline, TextBlock } from '#lib/features/documents/types.ts';
import { findSelectedCitation } from './citation-marks.ts';
import {
	continueAfterQuotePart,
	exitEmptyListItem,
	findLinkHref,
	leaveQuotePartAtStart,
	liftListItemAtStart,
	toggleList,
	toggleQuote,
	type ListKind
} from './commands.ts';
import {
	createHeadingDocument,
	createTextDocument,
	IdRegistry,
	readInlines,
	readTextBlocks,
	type CitationLabeler,
	type IdGenerator
} from './convert.ts';
import {
	applyMathDraft,
	collapseSelection,
	findSelectedMath,
	readMathDraft,
	type MathDraft
} from '../formulas/math-draft.ts';
import { FormulaAllowance } from '../formulas/formula-allowance.ts';
import { MathNodeView } from '../formulas/math-node-view.ts';
import { createClipboardSerializer } from './clipboard.ts';
import { parseSingleLineText, sanitizePastedSlice, type PasteMode } from './paste.ts';
import type { TextCaret } from '../canvas/canvas-editor.svelte.ts';
import type { DocumentLimitProblem } from '../core/document-limits.ts';
import { headingSchema, textSchema, type SimpleMarkName } from './schema.ts';
import { findTextLimitProblem } from './text-limits.ts';

export type TextEditTarget =
	| { kind: 'heading'; content: unknown }
	| { kind: 'caption'; content: unknown }
	| { kind: 'cell'; content: unknown }
	| { kind: 'fact'; part: FactPart; content: unknown }
	| { kind: 'text'; blocks: unknown };

export type TextEditResult =
	| { kind: 'unchanged' }
	| { kind: 'invalid'; reason: string }
	| { kind: 'changed'; field: 'content'; value: Inline[] }
	| { kind: 'changed'; field: 'caption'; value: Inline[] | undefined }
	| { kind: 'changed'; field: 'cell'; value: Inline[] }
	| { kind: 'changed'; field: 'fact'; value: Inline[] }
	| { kind: 'changed'; field: 'blocks'; value: TextBlock[] }
	| { kind: 'changed'; field: 'entries'; value: FactEntry[] };

export interface TextEditorOptions {
	mount: HTMLElement;
	target: TextEditTarget;
	labelCitation: CitationLabeler;
	createId: IdGenerator;
	documentIdentities: () => readonly string[];
	contentItemBudget: number;
	onRefused: (problem: DocumentLimitProblem) => void;
	onChange: () => void;
	onFinish: () => void;
	keys?: Readonly<Record<string, Command>>;
	onPaste?: (data: DataTransfer) => boolean;
	onEditCitation?: () => void;
}

const MARK_SHORTCUTS: Readonly<Record<string, SimpleMarkName>> = {
	'Mod-b': 'strong',
	'Mod-i': 'emphasis',
	'Mod-e': 'code',
	'Mod-,': 'subscript',
	'Mod-.': 'superscript'
};

function createMarkKeymap(schema: Schema): Record<string, Command> {
	return Object.fromEntries(
		Object.entries(MARK_SHORTCUTS).map(([key, mark]) => [key, toggleMark(schema.marks[mark])])
	);
}

function readPasteMode(dragging: { move: boolean } | null | undefined): PasteMode {
	if (!dragging) return 'clipboard';
	return dragging.move ? 'move' : 'dragCopy';
}

export class TextEditor {
	readonly kind: TextEditTarget['kind'];
	readonly schema: Schema;
	readonly view: EditorView;
	state = $state.raw<EditorState>() as EditorState;
	linkDraft = $state<string | undefined>();
	mathDraft = $state.raw<MathDraft | undefined>();
	readonly #initial: EditorNode;
	readonly #target: TextEditTarget;
	readonly #createId: IdGenerator;
	readonly #onChange: () => void;

	constructor(options: TextEditorOptions) {
		const { mount, target, labelCitation } = options;
		this.kind = target.kind;
		this.#target = target;
		this.#createId = options.createId;
		this.#onChange = options.onChange;
		this.schema = target.kind === 'text' ? textSchema : headingSchema;
		this.#initial =
			target.kind === 'text'
				? createTextDocument(this.schema, target.blocks, labelCitation)
				: createHeadingDocument(this.schema, target.content, labelCitation);
		const finish: Command = () => {
			options.onFinish();
			return true;
		};
		const requestLink: Command = () => {
			this.requestLink();
			return true;
		};
		const requestMath: Command = () => {
			this.requestMath();
			return true;
		};
		const editSelectedMath: Command = (state) => {
			if (!findSelectedMath(state)) return false;
			this.requestMath();
			return true;
		};
		const editSelectedCitation: Command = (state) => {
			const { onEditCitation } = options;
			if (!onEditCitation || !findSelectedCitation(state)) return false;
			onEditCitation();
			return true;
		};
		const structureKeys: Record<string, Command> =
			target.kind === 'text'
				? {
						Enter: chainCommands(exitEmptyListItem, continueAfterQuotePart),
						Backspace: chainCommands(liftListItemAtStart, leaveQuotePartAtStart),
						'Shift-Enter': () => true,
						'Mod-Shift-7': toggleList('numbered'),
						'Mod-Shift-8': toggleList('bulleted'),
						'Mod-Shift-9': toggleQuote
					}
				: { Enter: finish, 'Shift-Enter': () => true };
		this.state = EditorState.create({
			doc: this.#initial,
			plugins: [
				new Plugin({
					filterTransaction: (transaction, state) => {
						if (!transaction.docChanged) return true;
						const kind = findTextLimitProblem(
							state.doc,
							transaction.doc,
							options.contentItemBudget
						);
						if (kind) options.onRefused({ kind });
						return kind === undefined;
					}
				}),
				history(),
				keymap({
					Enter: chainCommands(editSelectedMath, editSelectedCitation),
					'Alt-=': requestMath
				}),
				keymap({ ...options.keys }),
				keymap({
					'Mod-z': undo,
					'Mod-Shift-z': redo,
					'Mod-y': redo,
					Escape: finish,
					'Mod-Enter': finish,
					'Mod-k': requestLink,
					...createMarkKeymap(this.schema)
				}),
				keymap(structureKeys),
				keymap(baseKeymap)
			]
		});
		const formulaAllowance = new FormulaAllowance();
		this.view = new EditorView(
			{ mount },
			{
				state: this.state,
				nodeViews: { math: (node) => new MathNodeView(node, formulaAllowance) },
				handleClickOn: (view, _position, node, nodePosition, _event, direct) => {
					if (!direct || node.type.name !== 'math') return false;
					const selection = NodeSelection.create(view.state.doc, nodePosition);
					view.dispatch(view.state.tr.setSelection(selection));
					this.requestMath();
					return true;
				},
				handleDOMEvents: {
					mousedown: () => {
						if (this.mathDraft) this.applyMath();
						return false;
					}
				},
				clipboardSerializer: createClipboardSerializer(this.schema, options.documentIdentities),
				transformPasted: (slice, view) =>
					sanitizePastedSlice(slice, {
						createId: options.createId,
						identities: options.documentIdentities(),
						mode: readPasteMode(view.dragging)
					}),
				clipboardTextParser:
					target.kind === 'text' ? undefined : (text) => parseSingleLineText(this.schema, text),
				handlePaste: (_view, event) =>
					event.clipboardData !== null && (options.onPaste?.(event.clipboardData) ?? false),
				dispatchTransaction: (transaction) => {
					this.state = this.state.apply(transaction);
					this.view.updateState(this.state);
					if (transaction.docChanged) options.onChange();
				}
			}
		);
	}

	run(command: Command): boolean {
		const handled = command(this.state, this.view.dispatch, this.view);
		this.view.focus();
		return handled;
	}

	toggleMark(mark: SimpleMarkName) {
		this.run(toggleMark(this.schema.marks[mark]));
	}

	toggleList(kind: ListKind) {
		this.run(toggleList(kind));
	}

	toggleQuote() {
		this.run(toggleQuote);
	}

	requestLink() {
		this.linkDraft = findLinkHref(this.state) ?? '';
	}

	closeLink() {
		this.linkDraft = undefined;
		this.view.focus();
	}

	get editsExistingMath(): boolean {
		return findSelectedMath(this.state) !== undefined;
	}

	requestMath() {
		this.linkDraft = undefined;
		const draft = readMathDraft(this.state);
		if (!draft) this.view.dispatch(collapseSelection(this.state));
		this.mathDraft = draft ?? { tex: '', alt: '' };
	}

	changeMath(draft: MathDraft) {
		this.mathDraft = draft;
		this.#onChange();
	}

	applyMath() {
		const transaction = this.mathDraft && applyMathDraft(this.state, this.mathDraft);
		if (transaction) {
			const { doc } = this.state;
			this.view.dispatch(transaction);
			if (this.state.doc === doc) return;
		}
		this.mathDraft = undefined;
		this.view.focus();
	}

	closeMath() {
		this.mathDraft = undefined;
		this.#onChange();
		this.view.focus();
	}

	#readDocument(): EditorNode {
		const transaction = this.mathDraft && applyMathDraft(this.state, this.mathDraft);
		return transaction ? this.state.apply(transaction).doc : this.state.doc;
	}

	focusAt(point: { x: number; y: number } | undefined) {
		const position = point && this.view.posAtCoords({ left: point.x, top: point.y });
		const doc = this.state.doc;
		const selection = position
			? TextSelection.near(doc.resolve(position.pos))
			: Selection.atEnd(doc);
		this.view.dispatch(this.state.tr.setSelection(selection));
		this.view.focus();
	}

	placeCaret(caret: TextCaret) {
		const { doc, tr } = this.state;
		const place = () => {
			if (caret === 'all') return new AllSelection(doc);
			if (caret === 'end') return Selection.atEnd(doc);
			const limit = (position: number) => Math.min(position, doc.content.size);
			return TextSelection.create(doc, limit(caret.anchor), limit(caret.head));
		};
		this.view.dispatch(tr.setSelection(place()));
		this.view.focus();
	}

	read(): TextEditResult {
		const doc = this.#readDocument();
		if (doc.eq(this.#initial)) return { kind: 'unchanged' };
		if (this.#target.kind === 'caption') {
			const content = readInlines(doc, new IdRegistry(this.#createId));
			const empty = doc.textContent.trim() === '' && content.every(({ type }) => type === 'text');
			return { kind: 'changed', field: 'caption', value: empty ? undefined : content };
		}
		if (this.#target.kind === 'cell' || this.#target.kind === 'fact') {
			const content = readInlines(doc, new IdRegistry(this.#createId));
			return { kind: 'changed', field: this.#target.kind, value: content };
		}
		if (this.#target.kind === 'heading') {
			const content = readInlines(doc, new IdRegistry(this.#createId));
			if (doc.textContent.trim() === '') {
				return { kind: 'invalid', reason: m.studio_text_empty_heading_reason() };
			}
			return { kind: 'changed', field: 'content', value: content };
		}
		const original = Array.isArray(this.#target.blocks) ? (this.#target.blocks as TextBlock[]) : [];
		return {
			kind: 'changed',
			field: 'blocks',
			value: readTextBlocks(doc, this.#initial, original, this.#createId)
		};
	}

	destroy() {
		this.view.destroy();
	}
}
