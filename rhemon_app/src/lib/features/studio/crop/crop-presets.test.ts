// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { CROP_PRESETS, resolvePresetRatio } from './crop-presets.ts';

const ratios = { image: 1.5, frame: 0.8 };

describe('resolvePresetRatio', () => {
	it('leaves the free preset unlocked', () => {
		expect(resolvePresetRatio('free', ratios)).toBeUndefined();
	});

	it('takes the ratio of the image or of the frame', () => {
		expect(resolvePresetRatio('original', ratios)).toBe(1.5);
		expect(resolvePresetRatio('frame', ratios)).toBe(0.8);
	});

	it('resolves every fixed preset', () => {
		const fixed = CROP_PRESETS.map(({ id }) => id).filter(
			(id) => id !== 'free' && id !== 'original' && id !== 'frame'
		);
		expect(fixed.map((id) => resolvePresetRatio(id, ratios))).toEqual([
			1,
			4 / 3,
			3 / 2,
			16 / 9,
			3 / 4
		]);
	});
});
