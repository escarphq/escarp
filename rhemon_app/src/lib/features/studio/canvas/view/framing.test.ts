// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { centerRect, fitRectZoom, revealRect } from './framing.ts';

const VIEW = { width: 1000, height: 600 };

describe('fitRectZoom', () => {
	it('fits the limiting side inside the padded view', () => {
		expect(fitRectZoom(VIEW, { x: 0, y: 0, width: 450, height: 100 }, 50)).toBe(2);
		expect(fitRectZoom(VIEW, { x: 0, y: 0, width: 100, height: 1000 }, 50)).toBe(0.5);
	});

	it('treats degenerate sizes as one pixel', () => {
		expect(fitRectZoom(VIEW, { x: 0, y: 0, width: 0, height: 0 }, 50)).toBe(500);
	});
});

describe('centerRect', () => {
	it('moves the rect center to the view center', () => {
		expect(centerRect(VIEW, { x: 100, y: 100, width: 200, height: 100 }, 2)).toEqual({
			x: 500 - 400,
			y: 300 - 300
		});
	});
});

describe('revealRect', () => {
	it('keeps the placement when the rect is already visible', () => {
		const placement = { zoom: 1, x: 0, y: 0 };
		expect(revealRect(VIEW, placement, { x: 10, y: 10, width: 100, height: 100 }, 40)).toBe(
			placement
		);
	});

	it('pans without zooming in when the rect fits at the current zoom', () => {
		const placement = { zoom: 1, x: 0, y: 0 };
		expect(revealRect(VIEW, placement, { x: 2000, y: 0, width: 100, height: 100 }, 40)).toEqual({
			zoom: 1,
			x: 500 - 2050,
			y: 300 - 50
		});
	});

	it('zooms out when the rect is larger than the view', () => {
		const result = revealRect(
			VIEW,
			{ zoom: 1, x: 0, y: 0 },
			{ x: 0, y: 0, width: 1840, height: 100 },
			40
		);
		expect(result.zoom).toBe(0.5);
		expect(result.x).toBe(500 - 920 * 0.5);
	});
});
