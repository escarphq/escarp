// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import {
	createFactEntry,
	insertFactEntry,
	moveFactEntry,
	readFactEntries,
	removeFactEntry,
	type FactDirection
} from '#lib/features/documents/facts.ts';
import { setNodeField } from '#lib/features/documents/operations.ts';
import type { FactEntry, NodeId } from '#lib/features/documents/types.ts';
import type { DocumentStore } from '../core/document-store.svelte.ts';

export type FactsStore = Pick<DocumentStore, 'committedDocument' | 'commit'>;

function isSameOrder(left: readonly FactEntry[], right: readonly FactEntry[]): boolean {
	return left.length === right.length && left.every((entry, index) => entry === right[index]);
}

function changeEntries(
	store: FactsStore,
	id: NodeId,
	label: string,
	change: (entries: readonly FactEntry[]) => FactEntry[]
): boolean {
	const { nodes } = store.committedDocument;
	if (!Object.hasOwn(nodes, id) || nodes[id].type !== 'facts') return false;
	const entries = readFactEntries(nodes[id]);
	const changed = change(entries);
	if (isSameOrder(entries, changed)) return false;
	return store.commit({ label, operations: [setNodeField(id, 'entries', changed)] });
}

export function addFact(
	store: FactsStore,
	id: NodeId,
	createId: () => string,
	afterId?: string
): string | undefined {
	const entry = createFactEntry(createId());
	const added = changeEntries(store, id, m.studio_history_add_fact(), (entries) =>
		insertFactEntry(entries, entry, afterId)
	);
	return added ? entry.id : undefined;
}

export function removeFact(store: FactsStore, id: NodeId, entryId: string): boolean {
	return changeEntries(store, id, m.studio_history_remove_fact(), (entries) =>
		removeFactEntry(entries, entryId)
	);
}

export function moveFact(
	store: FactsStore,
	id: NodeId,
	entryId: string,
	direction: FactDirection
): boolean {
	return changeEntries(store, id, m.studio_history_move_fact(), (entries) =>
		moveFactEntry(entries, entryId, direction)
	);
}
