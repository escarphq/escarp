// SPDX-License-Identifier: AGPL-3.0-only

import { applyTransaction, type Transaction } from '#lib/features/documents/operations.ts';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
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

	commit(transaction: Transaction, options: CommitOptions = {}) {
		this.#preview = undefined;
		if (transaction.operations.length === 0) return;
		const { document, inverse } = applyTransaction(this.#committed, transaction);
		this.#committed = document;
		this.#history = recordHistoryEntry(
			this.#history,
			{ transaction, inverse, coalesceKey: options.coalesceKey, recordedAt: performance.now() },
			HISTORY_LIMITS
		);
		this.onChange?.();
	}

	preview(transaction: Transaction) {
		this.#preview = applyTransaction(this.#committed, transaction).document;
	}

	cancelPreview() {
		this.#preview = undefined;
	}

	undo() {
		const taken = takeUndoEntry(this.#history);
		if (!taken) return;
		this.#preview = undefined;
		this.#committed = applyTransaction(this.#committed, taken.entry.inverse).document;
		this.#history = taken.history;
		this.onChange?.();
	}

	redo() {
		const taken = takeRedoEntry(this.#history);
		if (!taken) return;
		this.#preview = undefined;
		this.#committed = applyTransaction(this.#committed, taken.entry.transaction).document;
		this.#history = taken.history;
		this.onChange?.();
	}
}
