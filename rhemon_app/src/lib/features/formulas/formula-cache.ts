// SPDX-License-Identifier: AGPL-3.0-only

import { countMathElements, type FormulaDisplay } from './math-tree.ts';
import type { FormulaResult } from './render-formula.ts';

const MAX_CACHED_ELEMENTS = 100_000;
const CHARACTERS_PER_ELEMENT = 4;

interface CacheEntry {
	result: FormulaResult;
	weight: number;
	expiresAt: number;
}

export function createFormulaKey(tex: string, display: FormulaDisplay): string {
	return `${display}:${tex}`;
}

export class FormulaCache {
	readonly #entries = new Map<string, CacheEntry>();
	#totalWeight = 0;

	find(tex: string, display: FormulaDisplay): FormulaResult | undefined {
		const key = createFormulaKey(tex, display);
		const entry = this.#entries.get(key);
		if (!entry) return undefined;
		this.#remove(key, entry);
		if (entry.expiresAt <= performance.now()) return undefined;
		this.#add(key, entry);
		return entry.result;
	}

	store(tex: string, display: FormulaDisplay, result: FormulaResult, lifetime = Infinity) {
		const key = createFormulaKey(tex, display);
		const replaced = this.#entries.get(key);
		if (replaced) this.#remove(key, replaced);
		const elements = result.formula ? countMathElements(result.formula.children) : 0;
		const weight = 1 + elements + Math.ceil(tex.length / CHARACTERS_PER_ELEMENT);
		this.#add(key, { result, weight, expiresAt: performance.now() + lifetime });
		for (const [oldestKey, oldest] of this.#entries) {
			if (this.#totalWeight <= MAX_CACHED_ELEMENTS) return;
			this.#remove(oldestKey, oldest);
		}
	}

	#add(key: string, entry: CacheEntry) {
		this.#entries.set(key, entry);
		this.#totalWeight += entry.weight;
	}

	#remove(key: string, entry: CacheEntry) {
		this.#entries.delete(key);
		this.#totalWeight -= entry.weight;
	}
}
