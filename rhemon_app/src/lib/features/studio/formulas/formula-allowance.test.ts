// SPDX-License-Identifier: AGPL-3.0-only

import { expect, it } from 'vitest';
import type { RenderedFormula } from '#lib/features/formulas/math-tree.ts';
import { FormulaAllowance } from './formula-allowance.ts';

function createFormula(elements: number): RenderedFormula {
	const element = { tag: 'mi', attributes: {}, children: [] };
	return { display: 'inline', children: Array.from({ length: elements }, () => element) };
}

it('limits the elements that are shown at the same time', () => {
	const allowance = new FormulaAllowance();
	const large = createFormula(20_000);

	expect(allowance.claim(large)).toBe(true);
	expect(allowance.claim(large)).toBe(false);
	expect(allowance.claim(createFormula(5_000))).toBe(true);
	allowance.release(large);
	expect(allowance.claim(large)).toBe(true);
});
