// SPDX-License-Identifier: AGPL-3.0-only

import {
	applyTransaction,
	type AppliedTransaction,
	type Transaction
} from '#lib/features/documents/operations.ts';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import { findDocumentLimitProblem, type DocumentLimitProblem } from './document-limits.ts';
import {
	findHeightLimitProblem,
	holdHeights,
	keepSpaceBelow,
	type HeightLimitProblem
} from './document-height.ts';
import {
	EMPTY_HISTORY,
	isAtOrigin,
	recordHistoryEntry,
	takeRedoEntry,
	takeUndoEntry,
	type History,
	type HistoryLimits
} from './history.ts';

const HISTORY_LIMITS: HistoryLimits = { maxEntries: 200, coalesceWindow: 1000 };

export interface CommitOptions {
	coalesceKey?: string;
}

export class DocumentStore {
	#committed: ArticleDocument;
	#preview = $state.raw<ArticleDocument | undefined>(undefined);
	#history = $state.raw<History>(EMPTY_HISTORY);
	#heightProblem = $state.raw<HeightLimitProblem | undefined>(undefined);
	#limitProblem = $state.raw<DocumentLimitProblem | undefined>(undefined);
	#previewRefused = false;
	onChange: (() => void) | undefined;

	constructor(document: ArticleDocument) {
		this.#committed = $state.raw(document);
	}

	get document(): ArticleDocument {
		return this.#preview ?? this.#committed;
	}

	get committedDocument(): ArticleDocument {
		return this.#committed;
	}

	get changed(): boolean {
		return !isAtOrigin(this.#history);
	}

	get undoLabel(): string | undefined {
		return this.#history.past.at(-1)?.transaction.label;
	}

	get redoLabel(): string | undefined {
		return this.#history.future.at(-1)?.transaction.label;
	}

	get heightProblem(): HeightLimitProblem | undefined {
		return this.#heightProblem;
	}

	get limitProblem(): DocumentLimitProblem | undefined {
		return this.#limitProblem;
	}

	commit(requested: Transaction, options: CommitOptions = {}): boolean {
		const keepsProblem = this.#preview !== undefined && this.#previewRefused;
		this.#preview = undefined;
		this.#previewRefused = false;
		if (requested.operations.length === 0) return true;
		const { transaction, document, inverse } = this.#applyWithSpace(requested);
		this.#limitProblem = findDocumentLimitProblem(this.#committed, document);
		if (this.#limitProblem) return false;
		const problem = findHeightLimitProblem(this.#committed, document);
		if (problem || !keepsProblem) this.#heightProblem = problem;
		if (problem) return false;
		this.#committed = document;
		this.#history = recordHistoryEntry(
			this.#history,
			{ transaction, inverse, coalesceKey: options.coalesceKey, recordedAt: performance.now() },
			HISTORY_LIMITS
		);
		this.onChange?.();
		return true;
	}

	preview(requested: Transaction): boolean {
		this.#heightProblem = undefined;
		this.#limitProblem = undefined;
		this.#previewRefused = false;
		return this.previewInstead(requested);
	}

	previewInstead(requested: Transaction): boolean {
		const { document } = applyTransaction(this.#committed, requested);
		const problem = findHeightLimitProblem(this.#committed, document);
		if (problem) {
			this.#heightProblem = problem;
			this.#previewRefused = true;
			return false;
		}
		const held = holdHeights(this.#committed, document);
		this.#preview =
			held.length === 0
				? document
				: applyTransaction(document, { label: requested.label, operations: held }).document;
		return true;
	}

	dismissProblems() {
		this.#heightProblem = undefined;
		this.#limitProblem = undefined;
	}

	cancelPreview() {
		this.#preview = undefined;
		this.#previewRefused = false;
		this.#heightProblem = undefined;
		this.#limitProblem = undefined;
	}

	undo() {
		const taken = takeUndoEntry(this.#history);
		if (!taken) return;
		this.cancelPreview();
		this.#committed = applyTransaction(this.#committed, taken.entry.inverse).document;
		this.#history = taken.history;
		this.onChange?.();
	}

	redo() {
		const taken = takeRedoEntry(this.#history);
		if (!taken) return;
		this.cancelPreview();
		this.#committed = applyTransaction(this.#committed, taken.entry.transaction).document;
		this.#history = taken.history;
		this.onChange?.();
	}

	#applyWithSpace(requested: Transaction): AppliedTransaction & { transaction: Transaction } {
		const applied = applyTransaction(this.#committed, requested);
		const space = keepSpaceBelow(this.#committed, applied.document);
		if (space.length === 0) return { ...applied, transaction: requested };
		const transaction = { ...requested, operations: [...requested.operations, ...space] };
		return { ...applyTransaction(this.#committed, transaction), transaction };
	}
}
