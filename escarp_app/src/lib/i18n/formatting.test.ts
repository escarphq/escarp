// SPDX-License-Identifier: AGPL-3.0-only

import { beforeEach, describe, expect, it, vi } from 'vitest';
import {
	localizedDateTimeFormat,
	localizedListFormat,
	localizedNumberFormat
} from './formatting.ts';

const { getLocale } = vi.hoisted(() => ({ getLocale: vi.fn<() => string>() }));

vi.mock('#lib/paraglide/runtime.js', () => ({ getLocale }));

beforeEach(() => {
	getLocale.mockReturnValue('en');
});

describe('localized formats', () => {
	it('formats dates in the current language', () => {
		const dateFormat = localizedDateTimeFormat({ dateStyle: 'long', timeZone: 'UTC' });
		const date = new Date('2026-03-04T12:00:00Z');

		expect(dateFormat().format(date)).toBe('March 4, 2026');
		getLocale.mockReturnValue('de');
		expect(dateFormat().format(date)).toBe('4. März 2026');
	});

	it('formats numbers in the current language', () => {
		const numberFormat = localizedNumberFormat({ minimumFractionDigits: 1 });

		expect(numberFormat().format(1234.5)).toBe('1,234.5');
		getLocale.mockReturnValue('de');
		expect(numberFormat().format(1234.5)).toBe('1.234,5');
	});

	it('joins lists in the current language', () => {
		const listFormat = localizedListFormat({ type: 'conjunction' });

		expect(listFormat().format(['A', 'B', 'C'])).toBe('A, B, and C');
		getLocale.mockReturnValue('de');
		expect(listFormat().format(['A', 'B', 'C'])).toBe('A, B und C');
	});

	it('creates each format once per language', () => {
		const numberFormat = localizedNumberFormat();

		expect(numberFormat()).toBe(numberFormat());
	});
});
