// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { formatChartInput, parseChartNumber, type DecimalSeparator } from './number-input.ts';

function read(text: string, fallback: DecimalSeparator = '.') {
	const parsed = parseChartNumber(text, fallback);
	return parsed.kind === 'value' ? parsed.value : parsed.kind;
}

describe('parseChartNumber', () => {
	it.each([
		['12', 12],
		['1,5', 1.5],
		['1.5', 1.5],
		['1.234,56', 1234.56],
		['1,234.56', 1234.56],
		['1.234.567', 1234567],
		['1 234 567,8', 1234567.8],
		['1\u202f234', 1234],
		["1'234.5", 1234.5],
		['0,125', 0.125],
		['−7,5', -7.5],
		['12,5 %', 12.5],
		['€ 1,250.00', 1250],
		['1.5e-7', 1.5e-7],
		['.5', 0.5]
	])('reads %s', (text, value) => {
		expect(read(text)).toBe(value);
	});

	it('lets the language decide about a single group of three digits', () => {
		expect(read('1.234', '.')).toBe(1.234);
		expect(read('1.234', ',')).toBe(1234);
		expect(read('1,234', '.')).toBe(1234);
		expect(read('1,234', ',')).toBe(1.234);
	});

	it('tells missing values from zero', () => {
		expect(['', ' ', '–', 'n/a', '.'].map((text) => read(text))).toEqual(Array(5).fill(null));
		expect(read('0')).toBe(0);
		expect(Object.is(read('-0'), 0)).toBe(true);
	});

	it.each(['abc', '12 km', '2010-01-05', '1,23,4', '1.2.3', '1e16', '2010 2011', 'Infinity'])(
		'refuses %s',
		(text) => {
			expect(read(text)).toBe('invalid');
		}
	);

	it('reads back what it shows', () => {
		for (const value of [0, -1234.5, 1.234, 1e-7, 1e15]) {
			expect(read(formatChartInput(value, ','), ',')).toBe(value);
			expect(read(formatChartInput(value, '.'), '.')).toBe(value);
		}
	});
});
