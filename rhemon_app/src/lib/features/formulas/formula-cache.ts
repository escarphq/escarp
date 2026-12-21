// SPDX-License-Identifier: AGPL-3.0-only

import { countMathElements, type FormulaDisplay, type FormulaResolver } from './math-tree.ts';
import { renderFormula, type FormulaResult } from './render-formula.ts';

const MAX_CACHED_ELEMENTS = 100_000;

interface CacheEntry {
	result: FormulaResult;
	weight: number;
}

const entries = new Map<string, CacheEntry>();
let totalWeight = 0;

function weigh({ formula }: FormulaResult): number {
	return 1 + (formula ? countMathElements(formula.children) : 0);
}

function evictOldest() {
	for (const [key, { weight }] of entries) {
		if (totalWeight <= MAX_CACHED_ELEMENTS) return;
		entries.delete(key);
		totalWeight -= weight;
	}
}

export function renderCachedFormula(tex: string, display: FormulaDisplay): FormulaResult {
	const key = `${display}:${tex}`;
	const cached = entries.get(key);
	if (cached) {
		entries.delete(key);
		entries.set(key, cached);
		return cached.result;
	}
	const result = renderFormula(tex, display);
	const weight = weigh(result) + Math.ceil(tex.length / 4);
	entries.set(key, { result, weight });
	totalWeight += weight;
	evictOldest();
	return result;
}

export const resolveCachedFormula: FormulaResolver = (tex, display) =>
	renderCachedFormula(tex, display).formula;
