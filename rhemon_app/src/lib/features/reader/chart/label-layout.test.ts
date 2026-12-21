// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import {
	estimateTextWidth,
	findFittingTier,
	planCategoryLabels,
	spreadLabels,
	WIDTH_TIERS
} from './label-layout.ts';

describe('planCategoryLabels', () => {
	it('shows every short label where there is room and thins them out where there is not', () => {
		const years = Array.from({ length: 24 }, (_, index) => String(2000 + index));
		const { tiers, firstTiers } = planCategoryLabels(years, 2);

		expect(tiers[0].step).toBeGreaterThan(1);
		expect(tiers.at(-1)?.step).toBe(1);
		expect(firstTiers[0]).toBe(0);
		expect(firstTiers[1]).toBeGreaterThan(0);
	});

	it('turns long names upright instead of dropping them', () => {
		const names = ['Berlin', 'Hamburg', 'München', 'Köln', 'Frankfurt am Main', 'Stuttgart'];
		const { tiers, firstTiers } = planCategoryLabels(names, 2);

		expect(tiers[0]).toMatchObject({ step: 1, upright: true });
		expect(tiers.at(-1)).toMatchObject({ step: 1, upright: false });
		expect(tiers[2].reach).toBeLessThanOrEqual(tiers[0].reach);
		expect(firstTiers.every((tier) => tier === 0)).toBe(true);
	});

	it('drops upright labels that would still overlap', () => {
		const names = Array.from({ length: 200 }, (_, index) => `Municipality ${index}`);

		expect(planCategoryLabels(names, 2).tiers.every(({ step }) => step > 1)).toBe(true);
	});
});

describe('findFittingTier', () => {
	it('returns the first width at which printed values fit', () => {
		const tier = findFittingTier(['1,000,000'], 6, 2);

		expect(tier).toBeGreaterThan(0);
		expect((WIDTH_TIERS[tier ?? 0] - 2) / 6).toBeGreaterThan(estimateTextWidth('1,000,000'));
		expect(findFittingTier(['1,000,000'], 200, 2)).toBeUndefined();
	});
});

describe('spreadLabels', () => {
	it('separates crowded labels, keeps their order and stays inside the plot', () => {
		const spread = spreadLabels([98, 97, 10, 99], 10);

		expect(spread[2]).toBe(10);
		expect(spread[1]).toBeLessThan(spread[0]);
		expect(spread[0]).toBeLessThan(spread[3]);
		expect(spread[0] - spread[1]).toBeGreaterThanOrEqual(10);
		expect(Math.max(...spread)).toBeLessThanOrEqual(100);
	});

	it('shares the available height when labels cannot all fit', () => {
		const spread = spreadLabels(Array<number>(21).fill(50), 10);

		expect(Math.min(...spread)).toBeGreaterThanOrEqual(-1e-9);
		expect(Math.max(...spread)).toBeLessThanOrEqual(100);
	});
});
