// SPDX-License-Identifier: AGPL-3.0-only

import { countMathElements, type FormulaDisplay } from './math-tree.ts';
import type { FormulaResult } from './render-formula.ts';

const MAX_CACHED_ELEMENTS = 100_000;
const MAX_REMEMBERED_FAILURE_CHARACTERS = 2_000_000;
const CHARACTERS_PER_ELEMENT = 4;
const SECOND_MS = 1000;
const FAILURE_LIFETIMES_MS = [5 * SECOND_MS, 60 * SECOND_MS, 600 * SECOND_MS];

interface CacheEntry {
	result: FormulaResult;
	weight: number;
	expiresAt: number;
}

export function createFormulaKey(tex: string, display: FormulaDisplay): string {
	return `${display}:${tex}`;
}

function findFailureLifetime(failures: number): number {
	return FAILURE_LIFETIMES_MS[Math.min(failures, FAILURE_LIFETIMES_MS.length) - 1];
}

export class FormulaCache {
	readonly #entries = new Map<string, CacheEntry>();
	readonly #failures = new Map<string, number>();
	#totalWeight = 0;
	#failureCharacters = 0;

	find(tex: string, display: FormulaDisplay): FormulaResult | undefined {
		const key = createFormulaKey(tex, display);
		const entry = this.#entries.get(key);
		if (!entry || entry.expiresAt <= performance.now()) return undefined;
		this.#entries.delete(key);
		this.#entries.set(key, entry);
		return entry.result;
	}

	store(tex: string, display: FormulaDisplay, result: FormulaResult) {
		this.#forgetFailures(createFormulaKey(tex, display));
		this.#replace(tex, display, { result, expiresAt: Infinity });
	}

	storeFailure(tex: string, display: FormulaDisplay, result: FormulaResult) {
		const failures = this.#countFailure(createFormulaKey(tex, display));
		const expiresAt = performance.now() + findFailureLifetime(failures);
		this.#replace(tex, display, { result, expiresAt });
	}

	#countFailure(key: string): number {
		const failures = (this.#failures.get(key) ?? 0) + 1;
		this.#forgetFailures(key);
		this.#failures.set(key, failures);
		this.#failureCharacters += key.length;
		for (const oldestKey of this.#failures.keys()) {
			if (this.#failureCharacters <= MAX_REMEMBERED_FAILURE_CHARACTERS) break;
			this.#forgetFailures(oldestKey);
		}
		return failures;
	}

	#forgetFailures(key: string) {
		if (this.#failures.delete(key)) this.#failureCharacters -= key.length;
	}

	#replace(tex: string, display: FormulaDisplay, entry: Omit<CacheEntry, 'weight'>) {
		const key = createFormulaKey(tex, display);
		this.#remove(key);
		const { formula } = entry.result;
		const elements = formula ? countMathElements(formula.children) : 0;
		const weight = 1 + elements + Math.ceil(tex.length / CHARACTERS_PER_ELEMENT);
		this.#entries.set(key, { ...entry, weight });
		this.#totalWeight += weight;
		for (const oldestKey of this.#entries.keys()) {
			if (this.#totalWeight <= MAX_CACHED_ELEMENTS) return;
			this.#remove(oldestKey);
		}
	}

	#remove(key: string) {
		this.#totalWeight -= this.#entries.get(key)?.weight ?? 0;
		this.#entries.delete(key);
	}
}
