// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { placeCropWindow, placeOriginalImage, toCropPoint, toCropShares } from './crop-layout.ts';

const box = { x: -100, y: -50, width: 200, height: 100 };

describe('placeOriginalImage', () => {
	it('draws the crop over the whole box when the crop has the box ratio', () => {
		const crop = { x: 0.25, y: 0.25, width: 0.5, height: 0.5 };
		const image = placeOriginalImage(box, 2, crop, 'cover');
		expect(image).toEqual({ x: -200, y: -100, width: 400, height: 200 });
		expect(placeCropWindow(image, crop)).toEqual(box);
	});

	it('covers the box and centers a crop with another ratio', () => {
		const crop = { x: 0, y: 0, width: 0.5, height: 1 };
		const image = placeOriginalImage(box, 2, crop, 'cover');
		expect(image.width).toBe(400);
		expect(image.height).toBe(200);
		const window = placeCropWindow(image, crop);
		expect(window.x + window.width / 2).toBeCloseTo(0);
		expect(window.y + window.height / 2).toBeCloseTo(0);
		expect(window.width).toBeGreaterThanOrEqual(box.width);
	});

	it('shows the whole crop inside the box when contained', () => {
		const crop = { x: 0, y: 0, width: 1, height: 1 };
		const image = placeOriginalImage({ x: 0, y: 0, width: 100, height: 100 }, 2, crop, 'contain');
		expect(image).toEqual({ x: 0, y: 25, width: 100, height: 50 });
	});
});

describe('shares', () => {
	it('converts pixel offsets and points into shares of the image', () => {
		const image = { x: 10, y: 20, width: 200, height: 100 };
		expect(toCropShares(image, { x: 50, y: 25 })).toEqual({ x: 0.25, y: 0.25 });
		expect(toCropPoint(image, { x: 110, y: 70 })).toEqual({ x: 0.5, y: 0.5 });
	});
});
