// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import type { FontFamily } from '#lib/features/documents/types.ts';

export interface FontOption {
	font: FontFamily;
	describe: () => string;
	family: string;
	weights: readonly number[];
}

export const FONT_OPTIONS: readonly FontOption[] = [
	{
		font: 'sans',
		describe: m.studio_font_sans,
		family: 'var(--font-family-sans)',
		weights: [400, 500, 600, 700]
	},
	{
		font: 'reading',
		describe: m.studio_font_reading,
		family: 'var(--font-family-reading)',
		weights: [300, 400, 500, 600, 700]
	},
	{
		font: 'serif',
		describe: m.studio_font_serif,
		family: 'var(--font-family-serif)',
		weights: [400, 700]
	},
	{
		font: 'mono',
		describe: m.studio_font_mono,
		family: 'var(--font-family-mono)',
		weights: [100, 200, 300, 400, 500, 600, 700, 800]
	}
];

const WEIGHT_NAMES: Readonly<Record<number, () => string>> = {
	100: m.studio_weight_thin,
	200: m.studio_weight_extra_light,
	300: m.studio_weight_light,
	400: m.studio_weight_regular,
	500: m.studio_weight_medium,
	600: m.studio_weight_semibold,
	700: m.studio_weight_bold,
	800: m.studio_weight_extra_bold,
	900: m.studio_weight_black
};

export function describeWeight(weight: number): string {
	return WEIGHT_NAMES[weight]?.() ?? String(weight);
}

export function listWeights(font: FontFamily | undefined, current: number | undefined): number[] {
	const option = FONT_OPTIONS.find((candidate) => candidate.font === font) ?? FONT_OPTIONS[0];
	const weights = new Set(option.weights);
	if (current !== undefined) weights.add(current);
	return [...weights].sort((left, right) => left - right);
}
