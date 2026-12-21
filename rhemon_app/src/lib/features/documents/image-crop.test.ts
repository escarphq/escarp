// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import {
	canonicalizeCrop,
	cropForAspectRatio,
	getCropCenter,
	getCropZoom,
	measureCropAspectRatio,
	measureCropPixels,
	measureCropUpscale,
	MIN_CROP_SIZE,
	moveCrop,
	resizeCrop,
	resolveImageCrop,
	resolveImageFit,
	setCropCenter,
	setCropZoom,
	zoomCrop
} from './image-crop.ts';

const crop = { x: 0.25, y: 0.25, width: 0.5, height: 0.5 };

describe('resolveImageCrop', () => {
	it('ignores values that are not a complete crop', () => {
		expect(resolveImageCrop(undefined)).toBeUndefined();
		expect(resolveImageCrop('crop')).toBeUndefined();
		expect(resolveImageCrop({ x: 0, y: 0, width: 0.5 })).toBeUndefined();
		expect(resolveImageCrop({ x: 0, y: 0, width: Infinity, height: 0.5 })).toBeUndefined();
		expect(resolveImageCrop({ x: '0', y: 0, width: 0.5, height: 0.5 })).toBeUndefined();
	});

	it('treats the full image as no crop', () => {
		expect(resolveImageCrop({ x: 0, y: 0, width: 1, height: 1 })).toBeUndefined();
	});

	it('moves out-of-range values back into the image', () => {
		expect(resolveImageCrop({ x: 0.8, y: -1, width: 0.5, height: 5 })).toEqual({
			x: 0.5,
			y: 0,
			width: 0.5,
			height: 1
		});
		expect(resolveImageCrop({ x: 0, y: 0, width: 0, height: 0.5 })?.width).toBe(MIN_CROP_SIZE);
	});
});

describe('resolveImageFit', () => {
	it('defaults to cover', () => {
		expect(resolveImageFit(undefined)).toBe('cover');
		expect(resolveImageFit('stretch')).toBe('cover');
		expect(resolveImageFit('contain')).toBe('contain');
	});
});

describe('canonicalizeCrop', () => {
	it('removes a full crop', () => {
		expect(canonicalizeCrop({ x: 0, y: 0, width: 1, height: 1 })).toBeUndefined();
		expect(canonicalizeCrop({ x: 0.00001, y: 0, width: 0.99999, height: 1 })).toBeUndefined();
	});

	it('rounds to four decimals and stays inside the image', () => {
		expect(canonicalizeCrop({ x: 0.123456, y: 0.2, width: 0.876544, height: 0.3 })).toEqual({
			x: 0.1235,
			y: 0.2,
			width: 0.8765,
			height: 0.3
		});
		const result = canonicalizeCrop({ x: 0.33336, y: 0, width: 0.66666, height: 0.5 });
		expect(result!.x + result!.width).toBeLessThanOrEqual(1 + 1e-9);
	});

	it('keeps the minimum size and unknown fields', () => {
		const result = canonicalizeCrop({ x: 0.5, y: 0.5, width: 0.001, height: 0.5, extra: 1 });
		expect(result).toEqual({ x: 0.5, y: 0.5, width: MIN_CROP_SIZE, height: 0.5, extra: 1 });
	});
});

describe('measuring', () => {
	it('reports the pixel aspect ratio and size of a crop', () => {
		expect(measureCropAspectRatio({ x: 0, y: 0, width: 0.5, height: 1 }, 2)).toBe(1);
		expect(measureCropPixels(crop, { width: 2000, height: 1000 })).toEqual({
			width: 1000,
			height: 500
		});
	});
});

describe('measureCropUpscale', () => {
	const image = { width: 2000, height: 1000 };

	it('compares the drawn size with the pixels left in the crop', () => {
		const half = { x: 0, y: 0, width: 0.5, height: 1 };
		expect(measureCropUpscale(half, image, { width: 1000, height: 1000 }, 'cover')).toBe(1);
		expect(measureCropUpscale(half, image, { width: 2000, height: 1000 }, 'cover')).toBe(2);
		expect(measureCropUpscale(half, image, { width: 2000, height: 500 }, 'contain')).toBe(0.5);
	});
});

describe('cropForAspectRatio', () => {
	it('keeps the area and the center for a wider ratio', () => {
		const result = cropForAspectRatio(crop, 1, 4);
		expect(result.width / result.height).toBeCloseTo(4);
		expect(result.width * result.height).toBeCloseTo(0.25);
		expect(getCropCenter(result)).toEqual({ x: 0.5, y: 0.5 });
	});

	it('accounts for the image aspect ratio', () => {
		const result = cropForAspectRatio(crop, 2, 1);
		expect(measureCropAspectRatio(result, 2)).toBeCloseTo(1);
	});

	it('shrinks to fit and slides back into the image', () => {
		const result = cropForAspectRatio({ x: 0.7, y: 0.1, width: 0.3, height: 0.9 }, 1, 3);
		expect(result.width).toBeLessThanOrEqual(1);
		expect(result.x + result.width).toBeLessThanOrEqual(1 + 1e-9);
		expect(result.width / result.height).toBeCloseTo(3);
	});
});

describe('moveCrop', () => {
	it('moves and stops at the image edges', () => {
		expect(moveCrop(crop, 0.1, -0.1)).toEqual({ ...crop, x: 0.35, y: 0.15 });
		expect(moveCrop(crop, 5, -5)).toEqual({ ...crop, x: 0.5, y: 0 });
	});
});

describe('zoomCrop', () => {
	it('keeps the focus point at the same relative position', () => {
		const result = zoomCrop(crop, 2, { x: 0.25, y: 0.25 });
		expect(result).toEqual({ x: 0.25, y: 0.25, width: 0.25, height: 0.25 });
		const centered = zoomCrop(crop, 2, { x: 0.5, y: 0.5 });
		expect(getCropCenter(centered)).toEqual({ x: 0.5, y: 0.5 });
	});

	it('keeps the aspect ratio when zooming out and stops at the full image', () => {
		const wide = { x: 0.25, y: 0.375, width: 0.5, height: 0.25 };
		const result = zoomCrop(wide, 0.1, { x: 0.5, y: 0.5 });
		expect(result).toEqual({ x: 0, y: 0.25, width: 1, height: 0.5 });
	});

	it('stops at the minimum size', () => {
		const result = zoomCrop(crop, 1000, { x: 0.5, y: 0.5 });
		expect(result.width).toBeCloseTo(MIN_CROP_SIZE);
		expect(result.height).toBeCloseTo(MIN_CROP_SIZE);
	});
});

describe('numeric zoom and position', () => {
	it('reads zoom from the longer share and sets it around the center', () => {
		expect(getCropZoom(crop)).toBe(2);
		const result = setCropZoom(crop, 4);
		expect(result.width).toBeCloseTo(0.25);
		expect(getCropCenter(result).x).toBeCloseTo(0.5);
	});

	it('sets the center and keeps the crop inside', () => {
		const moved = setCropCenter(crop, { x: 0.4, y: 0.6 });
		expect(moved.x).toBeCloseTo(0.15);
		expect(moved.y).toBeCloseTo(0.35);
		expect(setCropCenter(crop, { x: 2, y: -1 })).toEqual({ ...crop, x: 0.5, y: 0 });
	});
});

describe('resizeCrop', () => {
	const NW = { x: -1, y: -1 } as const;
	const E = { x: 1, y: 0 } as const;
	const S = { x: 0, y: 1 } as const;
	const SE = { x: 1, y: 1 } as const;

	it('moves only the dragged edges', () => {
		expect(resizeCrop(crop, NW, { x: -0.1, y: 0.05 }, false)).toEqual({
			x: 0.15,
			y: 0.3,
			width: 0.6,
			height: 0.45
		});
		expect(resizeCrop(crop, E, { x: 0.1, y: 0.4 }, false)).toEqual({ ...crop, width: 0.6 });
	});

	it('stops at the image edge and at the minimum size', () => {
		expect(resizeCrop(crop, E, { x: 5, y: 0 }, false).width).toBeCloseTo(0.75);
		const collapsed = resizeCrop(crop, NW, { x: 5, y: 5 }, false);
		expect(collapsed.width).toBeCloseTo(MIN_CROP_SIZE);
		expect(collapsed.x).toBeCloseTo(0.75 - MIN_CROP_SIZE);
	});

	it('keeps the ratio from a corner around the opposite corner', () => {
		const wide = { x: 0.2, y: 0.2, width: 0.4, height: 0.2 };
		const result = resizeCrop(wide, SE, { x: 0.2, y: 0.01 }, true);
		expect(result.x).toBeCloseTo(0.2);
		expect(result.y).toBeCloseTo(0.2);
		expect(result.width / result.height).toBeCloseTo(2);
		expect(result.width).toBeCloseTo(0.6);
	});

	it('keeps the ratio from an edge around the center of the other axis', () => {
		const result = resizeCrop(crop, S, { x: 0, y: 0.2 }, true);
		expect(result.width).toBeCloseTo(0.7);
		expect(result.height).toBeCloseTo(0.7);
		expect(result.x).toBeCloseTo(0.15);
		expect(result.y).toBeCloseTo(0.25);
	});

	it('limits a locked resize to the room inside the image and to the minimum', () => {
		const grown = resizeCrop(crop, SE, { x: 5, y: 5 }, true);
		expect(grown.x + grown.width).toBeLessThanOrEqual(1 + 1e-9);
		expect(grown.width).toBeCloseTo(0.75);
		const edge = resizeCrop(crop, S, { x: 0, y: 5 }, true);
		expect(edge.width).toBeCloseTo(0.75);
		expect(edge.x).toBeCloseTo(0.125);
		const shrunk = resizeCrop(crop, SE, { x: -5, y: -5 }, true);
		expect(shrunk.width).toBeCloseTo(MIN_CROP_SIZE);
		expect(shrunk.height).toBeCloseTo(MIN_CROP_SIZE);
	});
});

describe('unknown fields of a crop', () => {
	it('survive editing', () => {
		const crop = resolveImageCrop({ x: 0.1, y: 0.1, width: 0.5, height: 0.5, shape: 'round' });
		expect(crop && canonicalizeCrop(moveCrop(crop, 0.1, 0))).toEqual({
			x: 0.2,
			y: 0.1,
			width: 0.5,
			height: 0.5,
			shape: 'round'
		});
	});
});
