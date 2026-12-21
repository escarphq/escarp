// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { MAX_FORMULA_LENGTH } from '#lib/features/documents/limits.ts';
import { DocumentStore } from '../core/document-store.svelte.ts';
import { setFormulaDescription, setFormulaSource } from './formula-actions.ts';

const FORMULA = { type: 'formula', tex: 'x', alt: 'x', origin: 'imported' };

function createStore(): DocumentStore {
	return new DocumentStore({
		schema: 1,
		root: 'article',
		nodes: {
			article: { type: 'article', children: ['title', 'formula'] },
			title: { type: 'heading', content: [{ type: 'text', text: 'Roots' }] },
			formula: FORMULA
		},
		sources: {}
	});
}

describe('formula actions', () => {
	it('keeps line breaks and turns typing into one undo step', () => {
		const store = createStore();

		setFormulaSource(store, 'formula', 'a\r\n');
		setFormulaSource(store, 'formula', 'a\r\n\tb');

		expect(store.document.nodes.formula).toEqual({ ...FORMULA, tex: 'a\n b' });
		store.undo();
		expect(store.document.nodes.formula).toEqual(FORMULA);
	});

	it('refuses a source beyond the limit and answers with the kept one', () => {
		const store = createStore();

		expect(setFormulaSource(store, 'formula', 'x'.repeat(MAX_FORMULA_LENGTH))).toHaveLength(
			MAX_FORMULA_LENGTH
		);
		setFormulaSource(store, 'formula', 'y');
		expect(setFormulaSource(store, 'formula', 'x'.repeat(MAX_FORMULA_LENGTH + 1))).toBe('y');
		expect(store.limitProblem).toEqual({ kind: 'formula' });
	});

	it('removes a blank description', () => {
		const store = createStore();

		setFormulaDescription(store, 'formula', '  ');

		expect(store.document.nodes.formula).toEqual({ type: 'formula', tex: 'x', origin: 'imported' });
	});
});
