// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { setFrame, type Transaction } from '#lib/features/documents/operations.ts';
import {
	EMPTY_HISTORY,
	isAtOrigin,
	recordHistoryEntry,
	takeRedoEntry,
	takeUndoEntry,
	type History,
	type HistoryEntry
} from './history.ts';

const LIMITS = { maxEntries: 3, coalesceWindow: 500 };

function moveTo(x: number): Transaction {
	return {
		label: 'Move',
		operations: [setFrame('shape', 'wide', { x, y: 0, width: 10, height: 10, z: 0 })]
	};
}

function createEntry(from: number, to: number, recordedAt: number, coalesceKey?: string) {
	return {
		transaction: moveTo(to),
		inverse: moveTo(from),
		coalesceKey,
		recordedAt
	} satisfies HistoryEntry;
}

function record(history: History, entry: HistoryEntry) {
	return recordHistoryEntry(history, entry, LIMITS);
}

describe('history', () => {
	it('undoes and redoes entries in order', () => {
		let history = record(EMPTY_HISTORY, createEntry(0, 1, 0));
		history = record(history, createEntry(1, 2, 1000));

		const undone = takeUndoEntry(history);
		expect(undone?.entry.inverse).toEqual(moveTo(1));

		const redone = takeRedoEntry(undone!.history);
		expect(redone?.entry.transaction).toEqual(moveTo(2));
		expect(redone?.history.past).toHaveLength(2);
		expect(redone?.history.future).toHaveLength(0);
	});

	it('reports nothing to undo or redo on an empty history', () => {
		expect(takeUndoEntry(EMPTY_HISTORY)).toBeUndefined();
		expect(takeRedoEntry(EMPTY_HISTORY)).toBeUndefined();
	});

	it('clears the redo stack when a new entry is recorded', () => {
		let history = record(EMPTY_HISTORY, createEntry(0, 1, 0));
		history = takeUndoEntry(history)!.history;
		expect(history.future).toHaveLength(1);

		history = record(history, createEntry(0, 5, 10));
		expect(history.future).toHaveLength(0);
		expect(takeRedoEntry(history)).toBeUndefined();
	});

	it('coalesces continuous entries with the same key into one', () => {
		let history = record(EMPTY_HISTORY, createEntry(0, 1, 0, 'nudge'));
		history = record(history, createEntry(1, 2, 200, 'nudge'));
		history = record(history, createEntry(2, 3, 400, 'nudge'));

		expect(history.past).toHaveLength(1);
		const [entry] = history.past;
		expect(entry.transaction.operations).toEqual([
			...moveTo(1).operations,
			...moveTo(2).operations,
			...moveTo(3).operations
		]);
		expect(entry.inverse.operations).toEqual([
			...moveTo(2).operations,
			...moveTo(1).operations,
			...moveTo(0).operations
		]);
	});

	it('starts a new entry after the window, for other keys and after undo', () => {
		let history = record(EMPTY_HISTORY, createEntry(0, 1, 0, 'nudge'));
		history = record(history, createEntry(1, 2, 2000, 'nudge'));
		expect(history.past).toHaveLength(2);

		history = record(history, createEntry(2, 3, 2100, 'resize'));
		expect(history.past).toHaveLength(3);

		history = takeUndoEntry(history)!.history;
		history = record(history, createEntry(2, 4, 2200, 'nudge'));
		expect(history.past).toHaveLength(3);
		expect(history.past.at(-1)?.transaction).toEqual(moveTo(4));
	});

	it('keeps a bounded number of entries', () => {
		let history = EMPTY_HISTORY;
		for (let step = 0; step < 5; step += 1) {
			history = record(history, createEntry(step, step + 1, step * 1000));
		}

		expect(history.past).toHaveLength(LIMITS.maxEntries);
		expect(history.past[0].transaction).toEqual(moveTo(3));
	});

	it('returns to the origin only when every recorded entry is undone', () => {
		let history = record(EMPTY_HISTORY, createEntry(0, 1, 0));
		expect(isAtOrigin(history)).toBe(false);
		history = takeUndoEntry(history)!.history;
		expect(isAtOrigin(history)).toBe(true);
		history = takeRedoEntry(history)!.history;
		expect(isAtOrigin(history)).toBe(false);
	});

	it('never reports the origin once trimmed entries can no longer be undone', () => {
		let history = EMPTY_HISTORY;
		for (let step = 0; step < LIMITS.maxEntries + 1; step += 1) {
			history = record(history, createEntry(step, step + 1, step * 1000));
		}
		while (history.past.length > 0) history = takeUndoEntry(history)!.history;
		expect(isAtOrigin(history)).toBe(false);
	});
});
