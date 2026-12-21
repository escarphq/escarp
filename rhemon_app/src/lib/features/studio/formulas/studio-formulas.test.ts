// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import { StudioFormulas } from './studio-formulas.svelte.ts';

function createDocument(formulas: string[]): ArticleDocument {
	return {
		schema: 1,
		root: 'root',
		nodes: {
			root: { type: 'article', children: formulas.map((_, index) => `formula-${index}`) },
			...Object.fromEntries(
				formulas.map((tex, index) => [`formula-${index}`, { type: 'formula', tex }])
			)
		},
		sources: {}
	};
}

function createGrid(index: number): string {
	return `\\begin{matrix}${'&'.repeat(180)}${'\\\\1'.repeat(99)}\\end{matrix}%${index}`;
}

describe('StudioFormulas', () => {
	beforeEach(() => void vi.spyOn(performance, 'now').mockReturnValue(0));
	afterEach(() => void vi.restoreAllMocks());

	it('shows new formulas at once and explains broken ones', async () => {
		const formulas = new StudioFormulas();

		expect(formulas.resolve('x', 'block')).toBeDefined();
		await formulas.examine(createDocument(['x', '\\foo']));

		expect(formulas.resolve('x', 'block')).toBeDefined();
		expect(formulas.find('\\foo', 'block')?.problem?.code).toBe('unknownCommand');
		expect(formulas.resolve('y', 'inline')).toBeDefined();
	});

	it('does not render formulas beyond the budget of the document', async () => {
		const formulas = new StudioFormulas();
		const grids = Array.from({ length: 12 }, (_, index) => createGrid(index));

		await formulas.examine(createDocument([...grids, 'x']));

		expect(grids.filter((tex) => formulas.resolve(tex, 'block'))).toHaveLength(2);
		expect(formulas.find('x', 'block')).toBeUndefined();
	});

	it('keeps its results while they stay the same', async () => {
		const formulas = new StudioFormulas();
		await formulas.examine(createDocument(['x']));
		const { examined } = formulas;

		await formulas.examine(createDocument(['x']));

		expect(formulas.examined).toBe(examined);
	});
});
