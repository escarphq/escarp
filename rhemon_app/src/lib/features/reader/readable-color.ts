// SPDX-License-Identifier: AGPL-3.0-only

import {
	layColorOver,
	measureContrast,
	TONE_TEXT_COLORS,
	type Tone
} from '#lib/features/documents/color-contrast.ts';
import { resolveColor } from '#lib/features/documents/colors.ts';

const MIN_CONTRAST = 4.5;

const PAGE_COLORS: Readonly<Record<Tone, string>> = { light: '#fafcfe', dark: '#0e1114' };

function pickText(fills: readonly string[], theme: Tone, preferred: string | undefined): string {
	const surface = fills.reduce((base, fill) => layColorOver(fill, base), PAGE_COLORS[theme]);
	const contrastOf = (color: string) => measureContrast(layColorOver(color, surface), surface);
	const candidates = [
		preferred,
		TONE_TEXT_COLORS[theme],
		TONE_TEXT_COLORS.light,
		TONE_TEXT_COLORS.dark
	].filter((color) => color !== undefined);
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
	const light = pickText(colors, 'light', wanted);
	const dark = pickText(colors, 'dark', wanted);
	return light === dark ? light : `light-dark(${light}, ${dark})`;
}
