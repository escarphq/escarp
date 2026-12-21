// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import { FormulaCache } from './formula-cache.ts';
import type { FormulaResult } from './render-formula.ts';

const FAILURE: FormulaResult = { problem: { code: 'tooComplex' } };

function createResult(elements: number): FormulaResult {
	const element = { tag: 'mi', attributes: {}, children: [] };
	return {
		formula: { display: 'block', children: Array.from({ length: elements }, () => element) }
	};
}

describe('FormulaCache', () => {
	afterEach(() => void vi.restoreAllMocks());

	it('evicts what was not used for the longest time', () => {
		const cache = new FormulaCache();
		cache.store('a', 'block', createResult(40_000));
		cache.store('b', 'block', createResult(40_000));
		cache.find('a', 'block');
		cache.store('c', 'block', createResult(40_000));

		expect(cache.find('a', 'block')).toBeDefined();
		expect(cache.find('b', 'block')).toBeUndefined();
		expect(cache.find('c', 'inline')).toBeUndefined();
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
		cache.store('c', 'block', createResult(60_000));
		expect(cache.find('a', 'block')).toBeUndefined();
		cache.storeFailure('a', 'block', FAILURE);

		now += 60_000;
		expect(cache.find('a', 'block')).toBe(FAILURE);
	});
});
