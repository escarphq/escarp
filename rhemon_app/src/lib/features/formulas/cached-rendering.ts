// SPDX-License-Identifier: AGPL-3.0-only

import { FormulaCache } from './formula-cache.ts';
import { countMathElements, type FormulaDisplay } from './math-tree.ts';
import { renderFormula, type FormulaResult } from './render-formula.ts';

const MAX_TURN_MS = 100;
const MAX_TURN_ELEMENTS = 25_000;

const cache = new FormulaCache();
let turn: { remainingMs: number; remainingElements: number } | undefined;

export function renderCachedFormula(tex: string, display: FormulaDisplay): FormulaResult {
	const cached = cache.find(tex, display);
	if (cached) return cached;
	const result = renderFormula(tex, display);
	cache.store(tex, display, result);
	return result;
}

export function renderWithinTurn(tex: string, display: FormulaDisplay): FormulaResult | undefined {
	if (!turn) {
		turn = { remainingMs: MAX_TURN_MS, remainingElements: MAX_TURN_ELEMENTS };
		setTimeout(() => (turn = undefined));
	}
	if (turn.remainingMs <= 0 || turn.remainingElements <= 0) return undefined;
	const start = performance.now();
	const result = renderCachedFormula(tex, display);
	turn.remainingMs -= performance.now() - start;
	turn.remainingElements -= result.formula ? countMathElements(result.formula.children) : 0;
	return result;
}
