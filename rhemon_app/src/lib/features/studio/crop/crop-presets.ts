// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';

export type CropPresetId = 'free' | 'original' | 'frame' | '1:1' | '4:3' | '3:2' | '16:9' | '3:4';

export interface CropPreset {
	id: CropPresetId;
	label: () => string;
}

export interface CropRatios {
	image: number;
	frame: number;
}

const FIXED_RATIOS: Readonly<Partial<Record<CropPresetId, number>>> = {
	'1:1': 1,
	'4:3': 4 / 3,
	'3:2': 3 / 2,
	'16:9': 16 / 9,
	'3:4': 3 / 4
};

export const CROP_PRESETS: readonly CropPreset[] = [
	{ id: 'free', label: m.studio_crop_ratio_free },
	{ id: 'original', label: m.studio_crop_ratio_original },
	{ id: 'frame', label: m.studio_crop_ratio_frame },
	{ id: '1:1', label: () => '1:1' },
	{ id: '4:3', label: () => '4:3' },
	{ id: '3:2', label: () => '3:2' },
	{ id: '16:9', label: () => '16:9' },
	{ id: '3:4', label: () => '3:4' }
];

export function resolvePresetRatio(id: CropPresetId, ratios: CropRatios): number | undefined {
	if (id === 'free') return undefined;
	if (id === 'original') return ratios.image;
	if (id === 'frame') return ratios.frame;
	return FIXED_RATIOS[id];
}
