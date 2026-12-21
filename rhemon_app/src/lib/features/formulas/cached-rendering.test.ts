// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { renderWithinTurn } from './cached-rendering.ts';

function createGrid(index: number): string {
	return `\\begin{matrix}${'&'.repeat(180)}${'\\\\1'.repeat(99)}\\end{matrix}%${index}`;
}

describe('renderWithinTurn', () => {
	it('leaves expensive work for later turns', async () => {
		const results = [1, 2, 3, 4, 5].map((index) => renderWithinTurn(createGrid(index), 'block'));

		expect(results[0]?.formula).toBeDefined();
		expect(results[4]).toBeUndefined();

		await new Promise((resolve) => setTimeout(resolve));
		expect(renderWithinTurn('x', 'block')?.formula).toBeDefined();
	});
});
