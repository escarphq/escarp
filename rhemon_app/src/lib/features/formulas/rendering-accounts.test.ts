// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { RenderingAccounts } from './rendering-accounts.ts';

describe('RenderingAccounts', () => {
	beforeEach(() => void vi.useFakeTimers());
	afterEach(() => void vi.useRealTimers());

	it('halves the used time of a document every minute', () => {
		const accounts = new RenderingAccounts();
		accounts.charge('article', 800);
		vi.advanceTimersByTime(60_000);
		accounts.charge('article', 100);
		vi.advanceTimersByTime(60_000);

		expect(accounts.findUsage('article')).toBeCloseTo(250);
		expect(accounts.findUsage('other')).toBe(0);
	});

	it('forgets the documents charged longest ago but not their usage', () => {
		const accounts = new RenderingAccounts();
		accounts.charge('article 0', 500);
		for (let index = 1; index <= 1000; index += 1) accounts.charge(`article ${index}`, 10);

		expect(accounts.isOverdrawn('article 0', 100)).toBe(false);
		expect(accounts.findUsage('article 0')).toBe(500);
		expect(accounts.findUsage('unknown')).toBe(500);
		expect(accounts.findUsage('article 1')).toBe(10);
	});

	it('reports a document as overdrawn once its usage reaches the limit', () => {
		const accounts = new RenderingAccounts();
		accounts.charge('article', 300);

		expect(accounts.isOverdrawn('article', 300)).toBe(true);
		vi.advanceTimersByTime(60_000);
		expect(accounts.isOverdrawn('article', 300)).toBe(false);
	});
});
