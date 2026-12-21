// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { resolveChartBackground } from './background.ts';

describe('resolveChartBackground', () => {
	it('chooses the theme by the lightness of the box', () => {
		const theme = (color: unknown) => resolveChartBackground({ background: { color } })?.theme;

		expect(theme('#101020')).toBe('dark');
		expect(theme('#ffef99')).toBe('light');
		expect(theme('#10102020')).toBeUndefined();
		expect(theme('red')).toBeUndefined();
		expect(resolveChartBackground(undefined)).toBeUndefined();
	});
});
