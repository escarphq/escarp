// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import { FormulaCache } from './formula-cache.ts';
import type { FormulaResult } from './render-formula.ts';

const FAILURE: FormulaResult = { problem: { code: 'tooComplex' } };
const MAX_CACHED_ELEMENTS = 100_000;
const HEAVY_ELEMENTS = 16_000;

function createResult(elements: number): FormulaResult {
	const element = { tag: 'mi', attributes: {}, children: [] };
	return {
		formula: { display: 'block', children: Array.from({ length: elements }, () => element) }
	};
}

function storeRepeatedly(
	cache: FormulaCache,
	tex: string,
	times: number,
	elements = HEAVY_ELEMENTS
) {
	for (let time = 0; time < times; time++) cache.store(tex, 'block', createResult(elements));
}

describe('FormulaCache', () => {
	afterEach(() => void vi.restoreAllMocks());

	it('evicts what was not used for the longest time for a more frequent formula', () => {
		const cache = new FormulaCache();
		cache.store('a', 'block', createResult(40_000));
		cache.store('b', 'block', createResult(40_000));
		cache.find('a', 'block');
		storeRepeatedly(cache, 'c', 2, 40_000);

		expect(cache.find('a', 'block')).toBeDefined();
		expect(cache.find('b', 'block')).toBeUndefined();
		expect(cache.find('c', 'block')).toBeDefined();
		expect(cache.find('c', 'inline')).toBeUndefined();
	});

	it('keeps frequently used formulas through churn by heavy formulas', () => {
		const cache = new FormulaCache();
		const lightFormulas = Array.from({ length: 200 }, (_, index) => `x_{${index}}`);
		for (const tex of lightFormulas) {
			cache.store(tex, 'inline', createResult(10));
			cache.find(tex, 'inline');
		}

		for (let index = 0; index < 1000; index++) {
			cache.store(`heavy ${index}`, 'block', createResult(HEAVY_ELEMENTS));
		}

		for (const tex of lightFormulas) expect(cache.find(tex, 'inline')).toBeDefined();
	});

	it('keeps hitting for a document with more heavy formulas than fit', () => {
		const cache = new FormulaCache();
		const formulas = Array.from({ length: 10 }, (_, index) => `heavy ${index}`);
		let hits = 0;
		for (let load = 0; load < 5; load++) {
			hits = 0;
			for (const tex of formulas) {
				if (cache.find(tex, 'block')) hits++;
				else cache.store(tex, 'block', createResult(HEAVY_ELEMENTS));
			}
		}

		expect(hits).toBe(Math.floor(MAX_CACHED_ELEMENTS / (HEAVY_ELEMENTS + 4)));
	});

	it('never holds more weight than its capacity', () => {
		const cache = new FormulaCache();
		const formulas = Array.from({ length: 50 }, (_, index) => `heavy ${index}`);
		for (const tex of formulas) storeRepeatedly(cache, tex, 15);

		const cached = formulas.filter((tex) => cache.find(tex, 'block'));
		expect(cached.length).toBeGreaterThan(0);
		expect(cached.length * (HEAVY_ELEMENTS + 4)).toBeLessThanOrEqual(MAX_CACHED_ELEMENTS);
	});

	it('lets formerly frequent formulas give way over time', () => {
		let now = 0;
		vi.spyOn(performance, 'now').mockImplementation(() => now);
		const cache = new FormulaCache();
		for (const tex of ['a', 'b']) {
			cache.store(tex, 'block', createResult(40_000));
			for (let hit = 0; hit < 20; hit++) cache.find(tex, 'block');
		}
		storeRepeatedly(cache, 'c', 20, 40_000);
		expect(cache.find('c', 'block')).toBeUndefined();

		now = 10 * 60 * 1000;
		cache.store('c', 'block', createResult(40_000));

		expect(cache.find('a', 'block')).toBeUndefined();
		expect(cache.find('b', 'block')).toBeDefined();
		expect(cache.find('c', 'block')).toBeDefined();
	});

	it('allows another attempt after a failure, later each time', () => {
		let now = 0;
		vi.spyOn(performance, 'now').mockImplementation(() => now);
		const cache = new FormulaCache();

		for (const lifetime of [5_000, 60_000, 600_000, 600_000]) {
			cache.storeFailure('a', 'block', FAILURE);
			now += lifetime - 1;
			expect(cache.find('a', 'block')).toBe(FAILURE);
			now += 1;
			expect(cache.find('a', 'block')).toBeUndefined();
		}
	});

	it('forgets failures after a success', () => {
		let now = 0;
		vi.spyOn(performance, 'now').mockImplementation(() => now);
		const cache = new FormulaCache();
		cache.storeFailure('a', 'block', FAILURE);
		cache.storeFailure('a', 'block', FAILURE);
		cache.store('a', 'block', createResult(1));
		cache.storeFailure('a', 'block', FAILURE);

		now = 5_000;
		expect(cache.find('a', 'block')).toBeUndefined();
	});

	it('remembers failures even when results push them out of the cache', () => {
		let now = 0;
		vi.spyOn(performance, 'now').mockImplementation(() => now);
		const cache = new FormulaCache();
		cache.storeFailure('a', 'block', FAILURE);
		now = 5_000;
		cache.storeFailure('a', 'block', FAILURE);
		cache.store('b', 'block', createResult(60_000));
		storeRepeatedly(cache, 'c', 3, 60_000);
		expect(cache.find('a', 'block')).toBeUndefined();
		cache.storeFailure('a', 'block', FAILURE);

		now += 60_000;
		expect(cache.find('a', 'block')).toBe(FAILURE);
	});
});
