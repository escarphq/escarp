// SPDX-License-Identifier: AGPL-3.0-only

import { resolveShapeFill } from '#lib/features/documents/shapes.ts';

export interface FillParts {
	color: string;
	opacity: number;
}

export interface HexInput {
	color: string;
	opacity?: number;
}

const FULL_OPACITY = 100;
const MAX_CHANNEL = 255;
const HEX_RADIX = 16;
const COLOR_LENGTH = 7;
const SHORT_HEX_PATTERN = /^#?([0-9a-f])([0-9a-f])([0-9a-f])$/i;
const HEX_PATTERN = /^#?([0-9a-f]{6}|[0-9a-f]{8})$/i;

export function splitFill(fill: unknown): FillParts | undefined {
	const resolved = resolveShapeFill(fill)?.toLowerCase();
	if (resolved === undefined) return undefined;
	const color = resolved.slice(0, COLOR_LENGTH);
	const alpha = resolved.slice(COLOR_LENGTH);
	if (alpha === '') return { color, opacity: FULL_OPACITY };
	return {
		color,
		opacity: Math.round((Number.parseInt(alpha, HEX_RADIX) / MAX_CHANNEL) * FULL_OPACITY)
	};
}

export function joinFill(color: string, opacity: number): string {
	const clamped = Math.min(Math.max(Math.round(opacity), 0), FULL_OPACITY);
	if (clamped === FULL_OPACITY) return color.toLowerCase();
	const alpha = Math.round((clamped / FULL_OPACITY) * MAX_CHANNEL);
	return `${color.toLowerCase()}${alpha.toString(HEX_RADIX).padStart(2, '0')}`;
}

export function parseHexInput(input: string): HexInput | undefined {
	const text = input.trim();
	const short = SHORT_HEX_PATTERN.exec(text);
	if (short) {
		const [, red, green, blue] = short;
		return { color: `#${red}${red}${green}${green}${blue}${blue}`.toLowerCase() };
	}
	const match = HEX_PATTERN.exec(text);
	if (!match) return undefined;
	return splitFill(`#${match[1]}`);
}

export function formatHex(color: string): string {
	return color.slice(1).toUpperCase();
}
