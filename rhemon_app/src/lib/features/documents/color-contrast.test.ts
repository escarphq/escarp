// SPDX-License-Identifier: AGPL-3.0-only

import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import {
	findSurfaceColor,
	layColorOver,
	measureContrast,
	mixColors,
	resolveBackgroundTone,
	TONE_TEXT_COLORS
} from './color-contrast.ts';
import { resolveGradient, type ResolvedBackground } from './node-style.ts';

function createBackground(fields: Partial<ResolvedBackground>): ResolvedBackground {
	return { color: undefined, gradient: undefined, image: undefined, ...fields };
}

describe('measureContrast', () => {
	it('spans from 1 for equal colors to 21 for black on white', () => {
		expect(measureContrast('#123456', '#123456')).toBe(1);
		expect(measureContrast('#000000', '#ffffff')).toBeCloseTo(21);
	});
});

describe('color blending', () => {
	it('mixes colors with their opacity and lays translucent colors over a base', () => {
		expect(mixColors('#000000', '#ffffff', 0.5)).toBe('#808080');
		expect(mixColors('#ff000000', '#ff0000', 0.5)).toBe('#ff000080');
		expect(layColorOver('#00000080', '#ffffff')).toBe('#7f7f7f');
	});
});

describe('resolveBackgroundTone', () => {
	it('picks the theme whose text stands out', () => {
		expect(resolveBackgroundTone(createBackground({ color: '#111827' }))).toBe('dark');
		expect(resolveBackgroundTone(createBackground({ color: '#fef3c7' }))).toBe('light');
	});

	it('keeps the site theme behind faint colors and images', () => {
		expect(resolveBackgroundTone(createBackground({ color: '#11182733' }))).toBeUndefined();
		const image = { media: 'a', fit: 'cover', x: 0.5, y: 0.5, scale: 1, opacity: 1 } as const;
		expect(resolveBackgroundTone(createBackground({ image }))).toBeUndefined();
		expect(resolveBackgroundTone(undefined)).toBeUndefined();
	});

	it('weighs gradient stops by the space they cover', () => {
		const gradient = resolveGradient({
			type: 'linear',
			angle: 0,
			stops: [
				{ color: '#ffffff', position: 0 },
				{ color: '#000000', position: 0.1 },
				{ color: '#000000', position: 1 }
			]
		});
		expect(resolveBackgroundTone(createBackground({ gradient }))).toBe('dark');
	});
});

describe('findSurfaceColor', () => {
	it('returns the color that shows through behind the content', () => {
		expect(findSurfaceColor(createBackground({ color: '#101020' }))).toBe('#101020');
		expect(findSurfaceColor(createBackground({ color: '#10102020' }))).toBeUndefined();
		expect(findSurfaceColor(undefined)).toBeUndefined();
	});
});

describe('tone text colors', () => {
	it('match the text color of the design tokens', () => {
		const tokens = readFileSync('src/lib/styles/tokens.css', 'utf8');
		const { light, dark } = TONE_TEXT_COLORS;
		expect(tokens).toContain(`--color-text: light-dark(${light}, ${dark})`);
	});
});
