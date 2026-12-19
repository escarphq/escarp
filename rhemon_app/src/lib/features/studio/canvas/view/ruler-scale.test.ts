// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { chooseRulerStep, formatRulerValue, listRulerTicks } from './ruler-scale.ts';

describe('chooseRulerStep', () => {
	it('picks the smallest 1, 2 or 5 step that keeps labels apart', () => {
		expect(chooseRulerStep(1, 56)).toBe(100);
		expect(chooseRulerStep(0.5, 56)).toBe(200);
		expect(chooseRulerStep(2, 56)).toBe(50);
		expect(chooseRulerStep(8, 56)).toBe(10);
		expect(chooseRulerStep(0.1, 56)).toBe(1000);
	});

	it('never goes below one design pixel', () => {
		expect(chooseRulerStep(400, 56)).toBe(1);
	});

	it('falls back for invalid scales', () => {
		expect(chooseRulerStep(0)).toBe(1);
		expect(chooseRulerStep(Number.NaN)).toBe(1);
	});
});

describe('listRulerTicks', () => {
	it('places major ticks at multiples of the step relative to the origin', () => {
		const ticks = listRulerTicks({ origin: 40, scale: 1, length: 300 });
		const major = ticks.filter((tick) => tick.major);
		expect(major.map((tick) => tick.value)).toEqual([0, 100, 200]);
		expect(major.map((tick) => tick.offset)).toEqual([40, 140, 240]);
	});

	it('includes negative values left of the origin', () => {
		const major = listRulerTicks({ origin: 250, scale: 1, length: 300 }).filter(
			(tick) => tick.major
		);
		expect(major.map((tick) => tick.value)).toEqual([-200, -100, 0]);
	});

	it('adds minor ticks only on whole design pixels', () => {
		const dense = listRulerTicks({ origin: 0, scale: 1, length: 100 });
		expect(dense.filter((tick) => !tick.major).map((tick) => tick.value)).toEqual([20, 40, 60, 80]);
		const fractional = listRulerTicks({ origin: 0, scale: 60, length: 300 });
		expect(fractional.map((tick) => [tick.value, tick.major])).toEqual([
			[0, true],
			[1, true],
			[2, true],
			[3, true],
			[4, true],
			[5, true]
		]);
	});

	it('follows zoom with the screen offsets', () => {
		const ticks = listRulerTicks({ origin: 0, scale: 2, length: 120 }).filter((tick) => tick.major);
		expect(ticks.map((tick) => [tick.value, tick.offset])).toEqual([
			[0, 0],
			[50, 100]
		]);
	});

	it('returns nothing for an empty ruler', () => {
		expect(listRulerTicks({ origin: 0, scale: 1, length: 0 })).toEqual([]);
	});
});

describe('formatRulerValue', () => {
	it('prints whole design pixels without negative zero', () => {
		expect(formatRulerValue(-0)).toBe('0');
		expect(formatRulerValue(-0.2)).toBe('0');
		expect(formatRulerValue(1200)).toBe('1200');
		expect(formatRulerValue(-40)).toBe('-40');
	});
});
