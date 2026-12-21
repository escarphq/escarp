// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { createNumberFormatter, createTickFormatter } from './numbers.ts';

describe('number formatting', () => {
	it('follows the language and never rounds values away', () => {
		expect(createNumberFormatter('en')(1234.5678)).toBe('1,234.5678');
		expect(createNumberFormatter('de')(1234.5678)).toBe('1.234,5678');
		expect(createNumberFormatter('en')(1e-9)).toBe('1E-9');
	});

	it('shortens large ticks only while they stay distinguishable', () => {
		expect(createTickFormatter([0, 25e6, 50e6], 'en')(25e6)).toBe('25M');
		expect(createTickFormatter([1e6, 1000001, 1000002], 'en')(1000001)).toBe('1,000,001');
	});
});
