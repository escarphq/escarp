// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import { findCitableSource } from '#lib/features/documents/citations.ts';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import { MAX_SOURCES } from '#lib/features/documents/limits.ts';
import { setSource } from '#lib/features/documents/operations.ts';
import type { ArticleDocument, CslItem, SourceId } from '#lib/features/documents/types.ts';
import { describeDocumentLimitProblem } from '../core/document-limits.ts';
import { isSameValue } from '../drafts/same-document.ts';
import type { StudioSession } from '../session/studio-session.svelte.ts';
import {
	removeSelectedCitation,
	renumberCitations,
	writeCitation,
	type CitationChoice
} from '../text/citation-marks.ts';
import { labelCitations } from '../text/session-editor.ts';
import type { TextEditor } from '../text/text-editor.svelte.ts';
import { planSourceRemoval } from './source-removal.ts';

export type SourceDialogRequest =
	| { kind: 'source'; sourceId: SourceId | undefined }
	| { kind: 'remove-source'; sourceId: SourceId }
	| { kind: 'citation'; textEditor: TextEditor };

export function canAddSource(document: ArticleDocument): boolean {
	return Object.keys(document.sources).length < MAX_SOURCES;
}

export function describeSourceLimit(): string {
	return m.studio_sources_limit_reached({ limit: MAX_SOURCES.toLocaleString('en') });
}

export class StudioSources {
	dialog = $state.raw<SourceDialogRequest | undefined>();
	readonly #session: StudioSession;

	constructor(session: StudioSession) {
		this.#session = session;
	}

	get holdsTextEdit(): boolean {
		return this.dialog?.kind === 'citation';
	}

	get problem(): string | undefined {
		const { limitProblem } = this.#session.editor.store;
		return limitProblem && describeDocumentLimitProblem(limitProblem);
	}

	openSource(sourceId?: SourceId) {
		this.dialog = { kind: 'source', sourceId };
	}

	openRemoval(sourceId: SourceId) {
		this.dialog = { kind: 'remove-source', sourceId };
	}

	openCitation(): boolean {
		const textEditor = this.#session.activeTextEditor;
		if (!textEditor) return false;
		this.dialog = { kind: 'citation', textEditor };
		return true;
	}

	close(request: SourceDialogRequest) {
		if (this.dialog !== request) return;
		this.dialog = undefined;
		if (request.kind === 'citation' && this.#isActive(request.textEditor)) {
			request.textEditor.view.focus();
		}
	}

	saveSource(sourceId: SourceId | undefined, item: CslItem): SourceId | undefined {
		const { store } = this.#session.editor;
		const { committedDocument } = store;
		const previous =
			sourceId === undefined ? undefined : findCitableSource(committedDocument, sourceId);
		if (sourceId !== undefined && !previous) return undefined;
		if (sourceId !== undefined && isSameValue(previous?.csl, item)) return sourceId;
		const id = sourceId ?? generateUuidV7();
		const committed = store.commit({
			label: previous ? m.simple_history_change_source() : m.simple_history_add_source(),
			operations: [setSource(id, { ...previous, csl: item })]
		});
		return committed ? id : undefined;
	}

	removeSource(sourceId: SourceId): boolean {
		const session = this.#session;
		session.finishTextEdit();
		const { store } = session.editor;
		const operations = planSourceRemoval(store.committedDocument, sourceId);
		if (!operations) return false;
		return store.commit({ label: m.simple_history_remove_source(), operations });
	}

	cite(textEditor: TextEditor, choice: CitationChoice) {
		if (!this.#isActive(textEditor) || choice.sources.length === 0) return;
		writeCitation(textEditor, generateUuidV7, choice);
		this.#renumber(textEditor);
	}

	removeCitation(textEditor: TextEditor) {
		if (!this.#isActive(textEditor)) return;
		removeSelectedCitation(textEditor);
		this.#renumber(textEditor);
	}

	#renumber(textEditor: TextEditor) {
		const session = this.#session;
		renumberCitations(
			textEditor,
			labelCitations(session.readCurrentDocument(), session.editor.tree)
		);
	}

	#isActive(textEditor: TextEditor): boolean {
		return this.#session.activeTextEditor === textEditor;
	}
}
