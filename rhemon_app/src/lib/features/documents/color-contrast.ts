// SPDX-License-Identifier: AGPL-3.0-only

import { resolveColor } from './colors.ts';
import type { ResolvedBackground, ResolvedGradient } from './node-style.ts';

export type Tone = 'light' | 'dark';

interface Rgba {
	red: number;
	green: number;
	blue: number;
	alpha: number;
}

export const TONE_TEXT_COLORS: Readonly<Record<Tone, string>> = {
	light: '#161b22',
	dark: '#f0f2f4'
};

const MAX_CHANNEL = 255;
const HEX_RADIX = 16;
const CHANNEL_DIGITS = 2;
const LUMINANCE_OFFSET = 0.05;
const MIN_TONE_ALPHA = 0.6;

function parseColor(color: string): Rgba | undefined {
	const resolved = resolveColor(color);
	if (resolved === undefined) return undefined;
	const readChannel = (index: number) => {
		const start = 1 + index * CHANNEL_DIGITS;
		const digits = resolved.slice(start, start + CHANNEL_DIGITS);
		return digits === '' ? MAX_CHANNEL : Number.parseInt(digits, HEX_RADIX);
	};
	return {
		red: readChannel(0),
		green: readChannel(1),
		blue: readChannel(2),
		alpha: readChannel(3) / MAX_CHANNEL
	};
}

function formatColor({ red, green, blue, alpha }: Rgba): string {
	const channels = alpha < 1 ? [red, green, blue, alpha * MAX_CHANNEL] : [red, green, blue];
	const digits = channels.map((channel) =>
		Math.round(channel).toString(HEX_RADIX).padStart(CHANNEL_DIGITS, '0')
	);
	return `#${digits.join('')}`;
}

function linearize(channel: number): number {
	const share = channel / MAX_CHANNEL;
	return share <= 0.04045 ? share / 12.92 : ((share + 0.055) / 1.055) ** 2.4;
}

function measureLuminance({ red, green, blue }: Rgba): number {
	return 0.2126 * linearize(red) + 0.7152 * linearize(green) + 0.0722 * linearize(blue);
}

export function measureContrast(first: string, second: string): number {
	const colors = [parseColor(first), parseColor(second)];
	const [darker, lighter] = colors
		.map((color) => (color ? measureLuminance(color) : 0))
		.sort((left, right) => left - right);
	return (lighter + LUMINANCE_OFFSET) / (darker + LUMINANCE_OFFSET);
}

export function mixColors(first: string, second: string, share: number): string {
	const start = parseColor(first);
	const end = parseColor(second);
	if (!start || !end) return first;
	const mix = (from: number, to: number) => from + (to - from) * share;
	return formatColor({
		red: mix(start.red, end.red),
		green: mix(start.green, end.green),
		blue: mix(start.blue, end.blue),
		alpha: mix(start.alpha, end.alpha)
	});
}

export function isOpaque(color: string): boolean {
	return parseColor(color)?.alpha === 1;
}

export function layColorOver(color: string, base: string): string {
	const top = parseColor(color);
	const bottom = parseColor(base);
	if (!top || !bottom) return base;
	const blend = (above: number, below: number) => above * top.alpha + below * (1 - top.alpha);
	return formatColor({
		red: blend(top.red, bottom.red),
		green: blend(top.green, bottom.green),
		blue: blend(top.blue, bottom.blue),
		alpha: 1
	});
}

function averageStops({ stops }: ResolvedGradient): string {
	const [first] = stops;
	const last = stops[stops.length - 1];
	const spans = [
		{ color: first.color, length: first.position },
		...stops.slice(1).map((stop, index) => ({
			color: mixColors(stops[index].color, stop.color, 0.5),
			length: stop.position - stops[index].position
		})),
		{ color: last.color, length: 1 - last.position }
	];
	let covered = 0;
	let average = first.color;
	for (const { color, length } of spans) {
		covered += length;
		if (length > 0) average = mixColors(average, color, length / covered);
	}
	return average;
}

function averageBackground({ color, gradient }: ResolvedBackground): string | undefined {
	if (!gradient) return color;
	const average = averageStops(gradient);
	return color === undefined || !isOpaque(color) ? average : layColorOver(average, color);
}

export function findSurfaceColor(background: ResolvedBackground | undefined): string | undefined {
	const color = background && averageBackground(background);
	const alpha = color === undefined ? undefined : parseColor(color)?.alpha;
	return alpha === undefined || alpha < MIN_TONE_ALPHA ? undefined : color;
}

export function resolveBackgroundTone(
	background: ResolvedBackground | undefined
): Tone | undefined {
	const color = findSurfaceColor(background);
	if (color === undefined) return undefined;
	const light = measureContrast(color, TONE_TEXT_COLORS.light);
	return light >= measureContrast(color, TONE_TEXT_COLORS.dark) ? 'light' : 'dark';
}
