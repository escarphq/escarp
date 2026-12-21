// SPDX-License-Identifier: AGPL-3.0-only

import { redo, redoDepth, undo, undoDepth } from 'prosemirror-history';
import { Selection, TextSelection } from 'prosemirror-state';
import { createContext, flushSync, tick } from 'svelte';
import { hasDesignedLayout } from '#lib/features/documents/layout.ts';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import { MAX_SECTION_DEPTH } from '#lib/features/documents/limits.ts';
import { setNodeField, setSource, type Operation } from '#lib/features/documents/operations.ts';
import { collapseControlCharacters } from '#lib/features/documents/plain-text.ts';
import type { CslItem, FactEntry, NodeId, SourceId } from '#lib/features/documents/types.ts';
import type { LibraryMedia } from '#lib/features/media/library-api.ts';
import { m } from '#lib/paraglide/messages.js';
import { describeHeightProblem } from '#lib/features/studio/canvas/breakpoints.ts';
import type { Point } from '#lib/features/studio/canvas/geometry.ts';
import type { Insertion } from '#lib/features/studio/canvas/placement.ts';
import { describeDocumentLimitProblem } from '#lib/features/studio/core/document-limits.ts';
import { replaceFigureMedia } from '#lib/features/studio/inspector/inspector-actions.ts';
import { createFigureInsertion } from '#lib/features/studio/media/figures.ts';
import type { StudioSession } from '#lib/features/studio/session/studio-session.svelte.ts';
import { openTextEditor } from '#lib/features/studio/text/session-editor.ts';
import type { TextEditor } from '#lib/features/studio/text/text-editor.svelte.ts';
import {
	createCitationLabeler,
	findSelectedCitation,
	removeSelectedCitation,
	renumberCitations,
	writeCitation,
	type CitationChoice
} from './citation-marks.ts';
import {
	FactFieldEditor,
	readFactEntries,
	type FactField,
	type FactPart
} from './fact-field-editor.svelte.ts';
import {
	canInsertSubsection,
	createFactsInsertion,
	createListInsertion,
	createTextInsertion,
	isEmptyText,
	planInsertion,
	planJoin,
	planSectionInsertion,
	type InsertionPlan,
	type InsertionPoint,
	type SectionRank
} from './insertion.ts';
import { listEditorRows, type EditorRow } from './outline.ts';
import { countCitations, planSourceRemoval } from './sources.ts';
import {
	DocumentOutline,
	planBlockMove,
	planDeletion,
	planHeadingRemoval,
	planSectionIndent,
	planSectionMove,
	planSectionOutdent,
	type Direction
} from './structure.ts';

export interface EditTarget {
	id: NodeId;
	fact?: FactField;
}

export type Caret = 'start' | 'end';

export type EditorDialog =
	| { kind: 'citation' }
	| { kind: 'source'; sourceId: SourceId | undefined }
	| { kind: 'remove-source'; sourceId: SourceId }
	| { kind: 'insert-image'; point: InsertionPoint }
	| { kind: 'replace-image'; nodeId: NodeId };

export type SectionChange = 'up' | 'down' | 'indent' | 'outdent' | 'remove-heading' | 'delete';

const ROW_ATTRIBUTE = 'data-row-key';
const FIELD_ATTRIBUTE = 'data-edit-field';

function isSameFact(left: FactField | undefined, right: FactField | undefined): boolean {
	return left?.entryId === right?.entryId && left?.part === right?.part;
}

export function describeField({ id, fact }: EditTarget): string {
	return fact ? `${id}/${fact.entryId}/${fact.part}` : id;
}

export class SimpleEditor {
	readonly session: StudioSession;
	textEditor = $state.raw<TextEditor | undefined>();
	dialog = $state.raw<EditorDialog | undefined>();
	previewing = $state(false);
	surface = $state<HTMLElement | undefined>();
	announcement = $state('');
	#fact = $state.raw<FactField | undefined>();
	#contextId = $state<NodeId | undefined>();
	#caret: Caret | undefined;
	#resting: string | undefined;

	readonly rows: readonly EditorRow[] = $derived.by(() => {
		const { document, tree } = this.session.editor;
		return listEditorRows(document, tree);
	});
	readonly outline = $derived.by(() => new DocumentOutline(this.session.document));
	readonly designed = $derived.by(() => {
		const { document, tree } = this.session.editor;
		return hasDesignedLayout(document, tree);
	});
	readonly problem = $derived.by(() => {
		const { textNotice, uploadNotice, editor } = this.session;
		const { limitProblem, heightProblem } = editor.store;
		if (textNotice) return textNotice;
		if (limitProblem) return describeDocumentLimitProblem(limitProblem);
		if (heightProblem) return describeHeightProblem(heightProblem);
		return uploadNotice;
	});

	constructor(session: StudioSession) {
		this.session = session;
		session.revealNode = (id) => void this.reveal(id);
		session.placeMedia = (media) => this.#placeMedia(media);
	}

	get undoable(): boolean {
		const { textEditor } = this;
		if (textEditor && undoDepth(textEditor.state) > 0) return true;
		return this.session.editor.store.undoLabel !== undefined;
	}

	get redoable(): boolean {
		const { textEditor } = this;
		if (textEditor && redoDepth(textEditor.state) > 0) return true;
		return this.session.editor.store.redoLabel !== undefined;
	}

	isActive({ id, fact }: EditTarget): boolean {
		return this.session.editor.textEdit?.id === id && isSameFact(this.#fact, fact);
	}

	remember(id: NodeId) {
		this.#contextId = id;
	}

	activate(target: EditTarget, options: { point?: Point; caret?: Caret } = {}) {
		if (this.isActive(target)) return;
		const { session } = this;
		session.finishTextEdit();
		session.textNotice = undefined;
		session.editor.store.dismissProblems();
		this.#contextId = target.id;
		this.#caret = options.caret;
		flushSync(() => {
			this.#fact = target.fact;
			session.editor.textEdit = { id: target.id, point: options.point };
		});
	}

	handleFieldFocus(target: EditTarget) {
		const resting = this.#resting === describeField(target);
		this.#resting = undefined;
		if (!resting) this.activate(target);
	}

	mountEditor(mount: HTMLElement): () => void {
		const { session } = this;
		const request = session.editor.textEdit;
		if (!request) return () => undefined;
		const created = this.#createEditor(mount);
		this.textEditor = created;
		if (!created) session.finishTextEdit();
		return () => {
			if (session.editor.textEdit === request) session.finishTextEdit();
			if (this.textEditor === created) this.textEditor = undefined;
			created?.destroy();
		};
	}

	#createEditor(mount: HTMLElement): TextEditor | undefined {
		const { session } = this;
		const request = session.editor.textEdit;
		if (!request) return undefined;
		const target: EditTarget = { id: request.id, fact: this.#fact };
		const editor = target.fact
			? this.#openFactEditor(mount, target.id, target.fact, request.point)
			: openTextEditor(session, request, mount, () => void this.rest(target));
		if (editor && this.#caret) this.#placeCaret(editor, this.#caret);
		return editor;
	}

	#openFactEditor(
		mount: HTMLElement,
		nodeId: NodeId,
		field: FactField,
		point: Point | undefined
	): TextEditor {
		const { session } = this;
		const editor = new FactFieldEditor(session, {
			mount,
			nodeId,
			field,
			labelCitation: createCitationLabeler(session.document),
			onFinish: () => {
				session.finishTextEdit();
				void this.rest({ id: nodeId, fact: field });
			}
		});
		session.attachTextEditor(editor);
		editor.focusAt(point);
		return editor;
	}

	#placeCaret(editor: TextEditor, caret: Caret) {
		const { state, view } = editor;
		const selection = caret === 'start' ? Selection.atStart(state.doc) : Selection.atEnd(state.doc);
		view.dispatch(state.tr.setSelection(selection));
	}

	#findField(target: EditTarget): HTMLElement | null | undefined {
		const key = CSS.escape(describeField(target));
		return this.surface?.querySelector<HTMLElement>(`[${FIELD_ATTRIBUTE}="${key}"]`);
	}

	#findRow(id: NodeId): HTMLElement | null | undefined {
		const row = this.rows.find((candidate) =>
			candidate.kind === 'locked' ? candidate.ids.includes(id) : candidate.id === id
		);
		return row && this.surface?.querySelector(`[${ROW_ATTRIBUTE}="${CSS.escape(row.key)}"]`);
	}

	async rest(target: EditTarget) {
		await tick();
		const field = this.#findField(target);
		if (!field) return;
		this.#resting = describeField(target);
		field.focus();
	}

	async restoreLostFocus() {
		await tick();
		const { activeElement } = document;
		if (activeElement !== null && activeElement !== document.body) return;
		const id = this.#contextId;
		if (id !== undefined && this.#findField({ id })) await this.rest({ id });
		else this.surface?.focus({ preventScroll: true });
	}

	async #focusActions(id: NodeId) {
		await tick();
		const row = this.#findRow(id);
		row?.scrollIntoView({ block: 'nearest' });
		row?.querySelector<HTMLElement>('[data-row-actions]')?.focus();
	}

	async reveal(id: NodeId) {
		this.previewing = false;
		await tick();
		const headingId = this.outline.isSection(id) ? this.outline.childrenOf(id)[0] : id;
		const row = this.#findRow(headingId);
		if (!row) return;
		row.scrollIntoView({ block: 'center' });
		const field = row.querySelector<HTMLElement>(
			`[${FIELD_ATTRIBUTE}], textarea:not(:disabled), a, button`
		);
		field?.focus();
	}

	#commit(label: string, operations: readonly Operation[] | undefined): boolean {
		if (!operations) return false;
		return this.session.editor.store.commit({ label, operations });
	}

	#readOutline(): DocumentOutline {
		this.session.finishTextEdit();
		return new DocumentOutline(this.session.editor.store.committedDocument);
	}

	readInsertionPoint(): InsertionPoint {
		const { textEditor } = this;
		const request = this.session.editor.textEdit;
		if (request && textEditor?.kind === 'text') {
			const blockIndex = textEditor.state.selection.$to.index(0);
			const last = textEditor.state.doc.childCount - 1;
			return { rowId: request.id, blockIndex: Math.min(blockIndex, last) };
		}
		const context = this.#contextId;
		const known = context !== undefined && Object.hasOwn(this.session.document.nodes, context);
		return { rowId: known ? context : undefined };
	}

	get subsectionAvailable(): boolean {
		return canInsertSubsection(this.session.document, this.readInsertionPoint(), MAX_SECTION_DEPTH);
	}

	async #finishInsertion(label: string, plan: InsertionPlan | undefined) {
		if (!plan || !this.#commit(label, plan.operations)) {
			await this.restoreLostFocus();
			return;
		}
		await tick();
		this.open(plan.nodeId);
	}

	open(id: NodeId) {
		const { nodes } = this.session.document;
		const node = nodes[id];
		switch (node.type) {
			case 'section':
				this.activate({ id: this.outline.childrenOf(id)[0] });
				break;
			case 'facts': {
				const [entry] = readFactEntries(this.session, id);
				if (entry) this.activate({ id, fact: { entryId: entry.id, part: 'label' } });
				break;
			}
			case 'heading':
			case 'text':
				this.activate({ id });
				break;
			default:
				void this.reveal(id);
		}
	}

	#insert(insertion: Insertion, point: InsertionPoint) {
		this.session.finishTextEdit();
		const { committedDocument } = this.session.editor.store;
		const plan = planInsertion(committedDocument, insertion, point, generateUuidV7);
		return this.#finishInsertion(insertion.label, plan);
	}

	insertSection(rank: SectionRank) {
		const point = this.readInsertionPoint();
		this.session.finishTextEdit();
		const label = m.studio_history_insert_section();
		const { committedDocument } = this.session.editor.store;
		const plan = planSectionInsertion(committedDocument, label, rank, point, generateUuidV7);
		return this.#finishInsertion(label, plan);
	}

	insertText(rowId?: NodeId) {
		const point = rowId === undefined ? this.readInsertionPoint() : { rowId };
		const insertion = createTextInsertion(m.studio_history_insert_text(), generateUuidV7);
		return this.#insert(insertion, point);
	}

	appendText() {
		const last = this.rows.at(-1);
		if (
			last?.kind === 'text' &&
			!last.grouped &&
			isEmptyText(this.session.document.nodes[last.id])
		) {
			this.activate({ id: last.id });
			return undefined;
		}
		return this.insertText(last?.kind === 'locked' ? last.ids.at(-1) : last?.id);
	}

	insertList(ordered: boolean) {
		const label = m.studio_history_insert_list();
		return this.#insert(
			createListInsertion(label, ordered, generateUuidV7),
			this.readInsertionPoint()
		);
	}

	insertFacts() {
		const label = m.simple_history_insert_facts();
		return this.#insert(createFactsInsertion(label, generateUuidV7), this.readInsertionPoint());
	}

	requestImage() {
		this.dialog = { kind: 'insert-image', point: this.readInsertionPoint() };
	}

	#placeMedia(media: LibraryMedia) {
		const { dialog, session } = this;
		if (dialog?.kind === 'replace-image') {
			replaceFigureMedia(session.editor, dialog.nodeId, media.id);
			this.closeDialog();
			void this.reveal(dialog.nodeId);
		} else if (dialog?.kind === 'insert-image') {
			this.closeDialog();
			void this.#insert(createFigureInsertion(media, generateUuidV7), dialog.point);
		}
	}

	closeDialog() {
		this.dialog = undefined;
		this.session.openMediaId = undefined;
	}

	changeSection(sectionId: NodeId, change: SectionChange) {
		const outline = this.#readOutline();
		const [headingId] = outline.childrenOf(sectionId);
		const { label, plan, announcement } = SECTION_CHANGES[change];
		const previousId = this.#findRowBefore(headingId);
		if (!this.#commit(label(), plan(outline, sectionId))) return;
		this.announcement = announcement();
		const remains = Object.hasOwn(this.session.document.nodes, headingId);
		void this.#focusActions(remains ? headingId : previousId);
	}

	isSectionChangeAvailable(sectionId: NodeId, change: SectionChange): boolean {
		return SECTION_CHANGES[change].plan(this.outline, sectionId) !== undefined;
	}

	#findRowBefore(id: NodeId): NodeId {
		const ids = this.rows.flatMap((row) => (row.kind === 'locked' ? [] : [row.id]));
		return ids[Math.max(ids.indexOf(id) - 1, 0)];
	}

	moveBlock(id: NodeId, direction: Direction) {
		const operations = planBlockMove(this.#readOutline(), id, direction);
		if (!this.#commit(m.studio_history_move(), operations)) return;
		this.announcement = m.simple_announce_moved();
		void this.#focusActions(id);
	}

	isBlockMoveAvailable(id: NodeId, direction: Direction): boolean {
		return planBlockMove(this.outline, id, direction) !== undefined;
	}

	isBlockDeletable(id: NodeId): boolean {
		return planDeletion(this.outline, id) !== undefined;
	}

	deleteBlock(id: NodeId): boolean {
		const outline = this.#readOutline();
		const previousId = this.#findRowBefore(id);
		if (!this.#commit(m.simple_history_delete(), planDeletion(outline, id))) return false;
		this.announcement = m.simple_announce_deleted();
		void this.#focusActions(previousId);
		return true;
	}

	setAlt(id: NodeId, value: string) {
		const node = this.session.document.nodes[id];
		const alt = collapseControlCharacters(value);
		if (node?.type !== 'figure' || node.alt === alt) return;
		this.session.editor.store.commit(
			{ label: m.studio_history_change_alt(), operations: [setNodeField(id, 'alt', alt)] },
			{ coalesceKey: `alt-${id}` }
		);
	}

	#changeFacts(
		id: NodeId,
		label: string,
		change: (entries: readonly FactEntry[]) => FactEntry[]
	): boolean {
		this.session.finishTextEdit();
		const entries = change(readFactEntries(this.session, id));
		return this.#commit(label, [setNodeField(id, 'entries', entries)]);
	}

	async addFact(id: NodeId, afterId?: string) {
		const entry: FactEntry = { id: generateUuidV7(), label: [], value: [] };
		const added = this.#changeFacts(id, m.simple_history_add_fact(), (entries) => {
			const index = entries.findIndex((candidate) => candidate.id === afterId);
			return entries.toSpliced(index === -1 ? entries.length : index + 1, 0, entry);
		});
		if (!added) return;
		await tick();
		this.activate({ id, fact: { entryId: entry.id, part: 'label' } });
	}

	async removeFact(id: NodeId, entryId: string) {
		this.#changeFacts(id, m.simple_history_remove_fact(), (entries) =>
			entries.filter((entry) => entry.id !== entryId)
		);
		await tick();
		this.#findRow(id)?.querySelector<HTMLElement>('[data-add-fact]')?.focus();
	}

	moveFact(id: NodeId, entryId: string, direction: Direction) {
		this.#changeFacts(id, m.studio_history_move(), (entries) => {
			const index = entries.findIndex((entry) => entry.id === entryId);
			const entry = entries[index];
			if (!entry) return [...entries];
			return entries
				.toSpliced(index, 1)
				.toSpliced(direction === 'up' ? index - 1 : index + 1, 0, entry);
		});
		this.announcement = m.simple_announce_moved();
	}

	openFact(id: NodeId, entryId: string, part: FactPart) {
		this.activate({ id, fact: { entryId, part } });
	}

	saveSource(sourceId: SourceId | undefined, item: CslItem): SourceId | undefined {
		const id = sourceId ?? generateUuidV7();
		const { sources } = this.session.editor.store.committedDocument;
		const previous = Object.hasOwn(sources, id) ? sources[id] : undefined;
		const label = previous ? m.simple_history_change_source() : m.simple_history_add_source();
		return this.#commit(label, [setSource(id, { ...previous, csl: item })]) ? id : undefined;
	}

	cite(choice: CitationChoice) {
		const { textEditor, session } = this;
		if (!textEditor || choice.sources.length === 0) return;
		writeCitation(textEditor, generateUuidV7, choice);
		renumberCitations(textEditor, createCitationLabeler(session.readCurrentDocument()));
		textEditor.view.focus();
	}

	removeCitation() {
		const { textEditor, session } = this;
		if (!textEditor) return;
		removeSelectedCitation(textEditor);
		renumberCitations(textEditor, createCitationLabeler(session.readCurrentDocument()));
		textEditor.view.focus();
	}

	countCitations(sourceId: SourceId): number {
		return countCitations(this.session.readCurrentDocument(), sourceId);
	}

	removeSource(sourceId: SourceId): boolean {
		this.session.finishTextEdit();
		const { committedDocument } = this.session.editor.store;
		const removed = this.#commit(
			m.simple_history_remove_source(),
			planSourceRemoval(committedDocument, sourceId)
		);
		if (removed) this.announcement = m.simple_announce_deleted();
		return removed;
	}

	undo() {
		const { textEditor, session } = this;
		if (textEditor && undoDepth(textEditor.state) > 0) {
			textEditor.run(undo);
			return;
		}
		session.finishTextEdit();
		session.editor.store.undo();
		void this.restoreLostFocus();
	}

	redo() {
		const { textEditor, session } = this;
		if (textEditor && redoDepth(textEditor.state) > 0) {
			textEditor.run(redo);
			return;
		}
		session.finishTextEdit();
		session.editor.store.redo();
		void this.restoreLostFocus();
	}

	togglePreview() {
		this.session.finishTextEdit();
		this.previewing = !this.previewing;
	}

	handleEditorKeydown(event: KeyboardEvent) {
		const { textEditor } = this;
		const id = this.session.editor.textEdit?.id;
		if (!textEditor || id === undefined || this.#fact || event.isComposing) return;
		if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
		if (!(event.target instanceof Node) || !textEditor.view.dom.contains(event.target)) return;
		if (!this.#runKey(event.key, id, textEditor)) return;
		event.preventDefault();
		event.stopPropagation();
	}

	#runKey(key: string, id: NodeId, textEditor: TextEditor): boolean {
		switch (key) {
			case 'Enter':
				if (findSelectedCitation(textEditor.state)) {
					this.dialog = { kind: 'citation' };
					return true;
				}
				return textEditor.kind === 'heading' && this.#continueBelow(id);
			case 'ArrowUp':
				return this.#isAtEdge(textEditor, 'up') && this.#step(id, 'up');
			case 'ArrowDown':
				return this.#isAtEdge(textEditor, 'down') && this.#step(id, 'down');
			case 'Backspace':
				return this.#mergeBackwards(id, textEditor);
			default:
				return false;
		}
	}

	#isAtEdge({ state, view }: TextEditor, direction: Direction): boolean {
		const { selection, doc } = state;
		if (!(selection instanceof TextSelection) || !selection.empty) return false;
		const edge = direction === 'up' ? Selection.atStart(doc) : Selection.atEnd(doc);
		return edge.$head.sameParent(selection.$head) && view.endOfTextblock(direction);
	}

	#step(id: NodeId, direction: Direction): boolean {
		const ids = this.rows.flatMap((row) =>
			row.kind === 'heading' || row.kind === 'text' ? [row.id] : []
		);
		const index = ids.indexOf(id);
		const next = index === -1 ? undefined : ids[direction === 'up' ? index - 1 : index + 1];
		if (next === undefined) return false;
		this.activate({ id: next }, { caret: direction === 'up' ? 'end' : 'start' });
		return true;
	}

	#continueBelow(id: NodeId): boolean {
		const index = this.rows.findIndex((row) => row.kind === 'heading' && row.id === id);
		const next = this.rows.at(index + 1);
		if (index !== -1 && index + 1 < this.rows.length && next?.kind === 'text' && !next.grouped) {
			this.activate({ id: next.id }, { caret: 'start' });
		} else {
			void this.insertText(id);
		}
		return true;
	}

	#mergeBackwards(id: NodeId, textEditor: TextEditor): boolean {
		const { selection, doc } = textEditor.state;
		if (!selection.empty || selection.from !== Selection.atStart(doc).from) return false;
		if (textEditor.kind === 'heading') return this.#dissolveHeading(id, doc.content.size === 0);
		if (textEditor.kind !== 'text' || selection.$head.depth !== 1) return false;
		const previousId = this.#findRowBefore(id);
		this.session.finishTextEdit();
		const { committedDocument } = this.session.editor.store;
		const node = committedDocument.nodes[id];
		if (isEmptyText(node)) {
			const operations = planDeletion(new DocumentOutline(committedDocument), id);
			if (this.#commit(m.simple_history_delete(), operations)) {
				this.#activateEnd(previousId);
				return true;
			}
		}
		if (this.#join(id, previousId)) return true;
		this.activate({ id }, { caret: 'start' });
		return true;
	}

	#activateEnd(id: NodeId) {
		const { type } = this.session.document.nodes[id];
		flushSync();
		if (type === 'text' || type === 'heading') this.activate({ id }, { caret: 'end' });
		else void this.#focusActions(id);
	}

	#join(id: NodeId, previousId: NodeId): boolean {
		const { committedDocument } = this.session.editor.store;
		const blocks: unknown = committedDocument.nodes[previousId].blocks;
		const operations = planJoin(committedDocument, id);
		if (!Array.isArray(blocks) || !this.#commit(m.simple_history_join(), operations)) return false;
		flushSync();
		this.activate({ id: previousId });
		const { textEditor } = this;
		if (!textEditor) return true;
		const { doc, tr } = textEditor.state;
		let position = 0;
		for (let index = 0; index < blocks.length; index += 1) position += doc.child(index).nodeSize;
		textEditor.view.dispatch(tr.setSelection(Selection.near(doc.resolve(position))));
		return true;
	}

	#dissolveHeading(headingId: NodeId, empty: boolean): boolean {
		const sectionId = this.outline.parentOf(headingId);
		if (!empty || sectionId === undefined || this.outline.isTitle(headingId)) return false;
		const previousId = this.#findRowBefore(headingId);
		const outline = this.#readOutline();
		this.session.textNotice = undefined;
		const operations = planHeadingRemoval(outline, sectionId);
		if (!this.#commit(m.simple_history_remove_heading(), operations)) return false;
		this.#activateEnd(previousId);
		return true;
	}
}

interface SectionChangeDefinition {
	label: () => string;
	announcement: () => string;
	plan: (outline: DocumentOutline, sectionId: NodeId) => Operation[] | undefined;
}

const SECTION_CHANGES: Readonly<Record<SectionChange, SectionChangeDefinition>> = {
	up: {
		label: m.studio_history_move,
		announcement: m.simple_announce_moved,
		plan: (outline, id) => planSectionMove(outline, id, 'up')
	},
	down: {
		label: m.studio_history_move,
		announcement: m.simple_announce_moved,
		plan: (outline, id) => planSectionMove(outline, id, 'down')
	},
	indent: {
		label: m.simple_history_indent,
		announcement: m.simple_announce_indented,
		plan: planSectionIndent
	},
	outdent: {
		label: m.simple_history_outdent,
		announcement: m.simple_announce_outdented,
		plan: planSectionOutdent
	},
	'remove-heading': {
		label: m.simple_history_remove_heading,
		announcement: m.simple_announce_deleted,
		plan: planHeadingRemoval
	},
	delete: {
		label: m.simple_history_delete,
		announcement: m.simple_announce_deleted,
		plan: planDeletion
	}
};

export const [getSimpleEditor, setSimpleEditor] = createContext<SimpleEditor>();
