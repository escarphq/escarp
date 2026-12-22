// SPDX-License-Identifier: AGPL-3.0-only

import { FrequencySketch } from './frequency-sketch.ts';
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
	readonly #frequencies = new FrequencySketch();
	#totalWeight = 0;
	#failureCharacters = 0;

	find(tex: string, display: FormulaDisplay): FormulaResult | undefined {
		const key = createFormulaKey(tex, display);
		const entry = this.#entries.get(key);
		if (!entry || entry.expiresAt <= performance.now()) return undefined;
		this.#frequencies.increment(key);
		this.#entries.delete(key);
		this.#entries.set(key, entry);
		return entry.result;
	}

	store(tex: string, display: FormulaDisplay, result: FormulaResult) {
		const key = createFormulaKey(tex, display);
		this.#forgetFailures(key);
		this.#replace(key, tex, { result, expiresAt: Infinity }, false);
	}

	storeFailure(tex: string, display: FormulaDisplay, result: FormulaResult) {
		const key = createFormulaKey(tex, display);
		const expiresAt = performance.now() + findFailureLifetime(this.#countFailure(key));
		this.#replace(key, tex, { result, expiresAt }, true);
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

	#replace(key: string, tex: string, entry: Omit<CacheEntry, 'weight'>, forced: boolean) {
		this.#frequencies.increment(key);
		this.#remove(key);
		const { formula } = entry.result;
		const elements = formula ? countMathElements(formula.children) : 0;
		const weight = 1 + elements + Math.ceil(tex.length / CHARACTERS_PER_ELEMENT);
		const victims = this.#findVictims(key, weight, forced);
		if (!victims) return;
		for (const victim of victims) this.#remove(victim);
		this.#entries.set(key, { ...entry, weight });
		this.#totalWeight += weight;
	}

	#findVictims(key: string, weight: number, forced: boolean): string[] | undefined {
		const frequency = this.#frequencies.estimate(key);
		const now = performance.now();
		const victims: string[] = [];
		let excess = this.#totalWeight + weight - MAX_CACHED_ELEMENTS;
		for (const [victimKey, victim] of this.#entries) {
			if (excess <= 0) break;
			const live = victim.expiresAt > now;
			if (!forced && live && this.#frequencies.estimate(victimKey) >= frequency) return undefined;
			victims.push(victimKey);
			excess -= victim.weight;
		}
		return excess <= 0 ? victims : undefined;
	}

	#remove(key: string) {
		this.#totalWeight -= this.#entries.get(key)?.weight ?? 0;
		this.#entries.delete(key);
	}
}
