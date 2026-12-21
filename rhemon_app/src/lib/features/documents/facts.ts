// SPDX-License-Identifier: AGPL-3.0-only

import type { DocumentNode, FactEntry, Inline } from './types.ts';

export type FactPart = 'label' | 'value';

export type FactDirection = 'up' | 'down';

export function readFactEntries(node: DocumentNode | undefined): FactEntry[] {
	return node?.type === 'facts' && Array.isArray(node.entries) ? (node.entries as FactEntry[]) : [];
}

export function createFactEntry(id: string): FactEntry {
	return { id, label: [], value: [] };
}

export function insertFactEntry(
	entries: readonly FactEntry[],
	entry: FactEntry,
	afterId?: string
): FactEntry[] {
	const index = entries.findIndex((candidate) => candidate.id === afterId);
	return entries.toSpliced(index === -1 ? entries.length : index + 1, 0, entry);
}

export function removeFactEntry(entries: readonly FactEntry[], entryId: string): FactEntry[] {
	return entries.filter((entry) => entry.id !== entryId);
}

export function moveFactEntry(
	entries: readonly FactEntry[],
	entryId: string,
	direction: FactDirection
): FactEntry[] {
	const index = entries.findIndex((entry) => entry.id === entryId);
	const target = direction === 'up' ? index - 1 : index + 1;
	const entry = entries[index];
	if (!entry || target < 0 || target >= entries.length) return [...entries];
	return entries.toSpliced(index, 1).toSpliced(target, 0, entry);
}

export function replaceFactPart(
	entries: readonly FactEntry[],
	entryId: string,
	part: FactPart,
	content: Inline[]
): FactEntry[] {
	return entries.map((entry) => (entry.id === entryId ? { ...entry, [part]: content } : entry));
}
