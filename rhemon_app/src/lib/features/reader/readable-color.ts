// SPDX-License-Identifier: AGPL-3.0-only

import { resolveColor } from '#lib/features/documents/colors.ts';

type Channels = readonly [red: number, green: number, blue: number];

interface Theme {
	background: Channels;
	text: string;
}

const HEX_RADIX = 16;
const MAX_CHANNEL = 255;
const MIN_CONTRAST = 4.5;
const LUMINANCE_OFFSET = 0.05;
const LUMINANCE_WEIGHTS: Channels = [0.2126, 0.7152, 0.0722];
const LINEAR_LIMIT = 0.04045;

const DARK_TEXT = '#161b22';
const LIGHT_TEXT = '#f0f2f4';

const THEMES: Readonly<Record<'light' | 'dark', Theme>> = {
	light: { background: readChannels('#fafcfe'), text: DARK_TEXT },
	dark: { background: readChannels('#0e1114'), text: LIGHT_TEXT }
};

function readChannel(color: string, index: number): number {
	const start = 1 + index * 2;
	return Number.parseInt(color.slice(start, start + 2), HEX_RADIX);
}

function readChannels(color: string): Channels {
	return [readChannel(color, 0), readChannel(color, 1), readChannel(color, 2)];
}

function readOpacity(color: string): number {
	return color.length > '#rrggbb'.length ? readChannel(color, 3) / MAX_CHANNEL : 1;
}

function composite(color: string, backdrop: Channels): Channels {
	const opacity = readOpacity(color);
	const channels = readChannels(color);
	const blend = (index: number) => channels[index] * opacity + backdrop[index] * (1 - opacity);
	return [blend(0), blend(1), blend(2)];
}

function toLinear(channel: number): number {
	const value = channel / MAX_CHANNEL;
	return value <= LINEAR_LIMIT ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
}

function measureLuminance(channels: Channels): number {
	return LUMINANCE_WEIGHTS.reduce(
		(sum, weight, index) => sum + weight * toLinear(channels[index]),
		0
	);
}

function measureContrast(first: Channels, second: Channels): number {
	const luminances = [measureLuminance(first), measureLuminance(second)];
	return (
		(Math.max(...luminances) + LUMINANCE_OFFSET) / (Math.min(...luminances) + LUMINANCE_OFFSET)
	);
}

function pickText(fills: readonly string[], theme: Theme, preferred: string | undefined): string {
	const surface = fills.reduce<Channels>(
		(backdrop, fill) => composite(fill, backdrop),
		theme.background
	);
	const contrastOf = (color: string) => measureContrast(composite(color, surface), surface);
	const candidates = [preferred, theme.text, DARK_TEXT, LIGHT_TEXT].filter(
		(color) => color !== undefined
	);
	return (
		candidates.find((color) => contrastOf(color) >= MIN_CONTRAST) ??
		candidates.reduce((best, color) => (contrastOf(color) > contrastOf(best) ? color : best))
	);
}

export function formatReadableText(
	fills: readonly unknown[],
	preferred?: unknown
): string | undefined {
	const colors = fills.map(resolveColor).filter((color) => color !== undefined);
	if (colors.length === 0) return undefined;
	const wanted = resolveColor(preferred);
	const light = pickText(colors, THEMES.light, wanted);
	const dark = pickText(colors, THEMES.dark, wanted);
	return light === dark ? light : `light-dark(${light}, ${dark})`;
}
