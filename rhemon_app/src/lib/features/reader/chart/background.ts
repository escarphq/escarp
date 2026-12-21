// SPDX-License-Identifier: AGPL-3.0-only

import { resolveColor } from '#lib/features/documents/colors.ts';

export interface ChartBackground {
	color: string;
	theme: 'light' | 'dark';
}

const OPAQUE_ALPHA = 0.75;
const LIGHT_LUMINANCE = 0.4;
const CHANNEL_WEIGHTS: readonly number[] = [0.299, 0.587, 0.114];
const MAX_CHANNEL = 255;
const HEX_RADIX = 16;

function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === 'object' && value !== null;
}

function readChannel(color: string, index: number): number {
	const start = 1 + index * 2;
	return Number.parseInt(color.slice(start, start + 2) || 'ff', HEX_RADIX) / MAX_CHANNEL;
}

export function resolveChartBackground(style: unknown): ChartBackground | undefined {
	const background = isRecord(style) ? style.background : undefined;
	const color = isRecord(background) ? resolveColor(background.color) : undefined;
	if (color === undefined || readChannel(color, CHANNEL_WEIGHTS.length) < OPAQUE_ALPHA) {
		return undefined;
	}
	const lightness = CHANNEL_WEIGHTS.reduce(
		(sum, weight, index) => sum + weight * readChannel(color, index),
		0
	);
	return { color, theme: lightness > LIGHT_LUMINANCE ? 'light' : 'dark' };
}
