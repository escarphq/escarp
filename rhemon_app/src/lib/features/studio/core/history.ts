// SPDX-License-Identifier: AGPL-3.0-only

import type { Transaction } from '#lib/features/documents/operations.ts';

export interface HistoryEntry {
	transaction: Transaction;
	inverse: Transaction;
	coalesceKey: string | undefined;
	recordedAt: number;
}

export interface History {
	past: readonly HistoryEntry[];
	future: readonly HistoryEntry[];
	openEntry: HistoryEntry | undefined;
	trimmed: boolean;
}

export interface HistoryLimits {
	maxEntries: number;
	coalesceWindow: number;
}

export const EMPTY_HISTORY: History = {
	past: [],
	future: [],
	openEntry: undefined,
	trimmed: false
};

function canCoalesce(previous: HistoryEntry, entry: HistoryEntry, window: number) {
	return (
		entry.coalesceKey !== undefined &&
		previous.coalesceKey === entry.coalesceKey &&
		entry.recordedAt - previous.recordedAt <= window
	);
}

function mergeEntries(previous: HistoryEntry, entry: HistoryEntry): HistoryEntry {
	return {
		transaction: {
			label: entry.transaction.label,
			operations: [...previous.transaction.operations, ...entry.transaction.operations]
		},
		inverse: {
			label: entry.inverse.label,
			operations: [...entry.inverse.operations, ...previous.inverse.operations]
		},
		coalesceKey: entry.coalesceKey,
		recordedAt: entry.recordedAt
	};
}

export function recordHistoryEntry(
	history: History,
	entry: HistoryEntry,
	limits: HistoryLimits
): History {
	const previous = history.openEntry;
	const coalesce =
		previous !== undefined &&
		previous === history.past.at(-1) &&
		canCoalesce(previous, entry, limits.coalesceWindow);
	const recorded = coalesce ? mergeEntries(previous, entry) : entry;
	const past = coalesce ? [...history.past.slice(0, -1), recorded] : [...history.past, recorded];
	return {
		past: past.slice(-limits.maxEntries),
		future: [],
		openEntry: recorded,
		trimmed: history.trimmed || past.length > limits.maxEntries
	};
}

export function takeUndoEntry(
	history: History
): { entry: HistoryEntry; history: History } | undefined {
	const entry = history.past.at(-1);
	if (!entry) return undefined;
	return {
		entry,
		history: {
			past: history.past.slice(0, -1),
			future: [...history.future, entry],
			openEntry: undefined,
			trimmed: history.trimmed
		}
	};
}

export function takeRedoEntry(
	history: History
): { entry: HistoryEntry; history: History } | undefined {
	const entry = history.future.at(-1);
	if (!entry) return undefined;
	return {
		entry,
		history: {
			past: [...history.past, entry],
			future: history.future.slice(0, -1),
			openEntry: undefined,
			trimmed: history.trimmed
		}
	};
}

export function isAtOrigin(history: History): boolean {
	return history.past.length === 0 && !history.trimmed;
}
