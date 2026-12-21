// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { ArticleDocument, FactEntry, FactsNode } from '#lib/features/documents/types.ts';
import { DocumentStore } from '../core/document-store.svelte.ts';
import { addFact, moveFact, removeFact } from './fact-actions.ts';

const FACTS: FactsNode = {
	type: 'facts',
	entries: [
		{ id: 'born', label: [{ type: 'text', text: 'Born' }], value: [], later: 1 },
		{
			id: 'died',
			label: [{ type: 'text', text: 'Died' }],
			value: [{ type: 'citation', sources: ['source'] }]
		}
	],
	later: { kept: true }
};

function createStore() {
	const document: ArticleDocument = {
		schema: 1,
		root: 'article',
		nodes: {
			article: { type: 'article', children: ['title', 'facts'] },
			title: { type: 'heading', content: [] },
			facts: FACTS
		},
		sources: {}
	};
	return new DocumentStore(document);
}

function readEntries(store: DocumentStore): FactEntry[] {
	return store.document.nodes.facts.entries as FactEntry[];
}

function listIds(store: DocumentStore): string[] {
	return readEntries(store).map(({ id }) => id);
}

describe('fact box actions', () => {
	it('adds an empty entry after another one and takes it back in one step', () => {
		const store = createStore();
		expect(addFact(store, 'facts', () => 'new', 'born')).toBe('new');
		expect(listIds(store)).toEqual(['born', 'new', 'died']);
		expect(readEntries(store)[1]).toEqual({ id: 'new', label: [], value: [] });

		store.undo();
		expect(store.document.nodes.facts).toEqual(FACTS);
	});

	it('removes and moves entries and keeps unknown fields and citations', () => {
		const store = createStore();
		expect(moveFact(store, 'facts', 'died', 'up')).toBe(true);
		expect(listIds(store)).toEqual(['died', 'born']);
		expect(removeFact(store, 'facts', 'died')).toBe(true);

		expect(store.document.nodes.facts).toEqual({ ...FACTS, entries: [FACTS.entries[0]] });
		store.undo();
		expect(readEntries(store)[0]).toEqual(FACTS.entries[1]);
	});

	it('records nothing for moves past the edge or for other elements', () => {
		const store = createStore();
		expect(moveFact(store, 'facts', 'born', 'up')).toBe(false);
		expect(removeFact(store, 'facts', 'missing')).toBe(false);
		expect(addFact(store, 'title', () => 'new')).toBeUndefined();
		expect(store.undoLabel).toBeUndefined();
	});
});
