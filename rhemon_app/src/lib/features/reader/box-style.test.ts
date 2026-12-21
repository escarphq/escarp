// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { DocumentNode, NodeStyle } from '#lib/features/documents/types.ts';
import { describeBox, formatGradient, formatPolygon, formatTileImage } from './box-style.ts';
import type { ResolvedMedia } from './media.ts';

function createText(style?: NodeStyle): DocumentNode {
	return { type: 'text', blocks: [], ...(style ? { style } : {}) };
}

describe('describeBox', () => {
	it('adds nothing to unstyled nodes', () => {
		expect(describeBox(createText())).toEqual({
			classes: [],
			style: '',
			tone: undefined,
			paint: undefined
		});
	});

	it('describes a styled box with its tone', () => {
		const box = describeBox(
			createText({
				background: { color: '#111827' },
				border: { color: '#f59e0b', width: 2, line: 'dotted' },
				padding: 12
			})
		);

		expect(box.classes).toEqual(['box', 'own-background', 'own-border', 'own-padding']);
		expect(box.tone).toBe('dark');
		expect(box.paint).toBeUndefined();
		expect(box.style).toContain('--node-color: #111827');
		expect(box.style).toContain('--node-border-line: dotted');
	});

	it('never lets document values escape their declaration', () => {
		const box = describeBox(createText({ background: { color: '#fff; position: fixed' } }));

		expect(box.style).not.toContain('position');
	});

	it('casts shadows along the outline of paths and polygons', () => {
		const shadows = [{ x: 1, y: 2, blur: 4, color: '#000000' }];
		const star = describeBox({ type: 'shape', shape: 'star', fill: '#000000', style: { shadows } });
		const text = describeBox(createText({ shadows }));

		expect(star.classes).toEqual(['outlined']);
		expect(star.style).toContain('--node-filter: drop-shadow(');
		expect(text.style).toContain('--node-shadow: ');
	});
});

describe('formatGradient', () => {
	const stops = [
		{ color: '#000000', position: 0 },
		{ color: '#ffffff', position: 0.335 }
	];

	it('formats linear and radial gradients', () => {
		expect(formatGradient({ type: 'linear', angle: 45, stops })).toBe(
			'linear-gradient(45deg, #000000 0%, #ffffff 33.5%)'
		);
		expect(formatGradient({ type: 'radial', x: 0.25, y: 1, radius: 0.5, stops })).toBe(
			'radial-gradient(circle calc(0.5 * 100cqmax) at 25% 100%, #000000 0%, #ffffff 33.5%)'
		);
	});
});

describe('formatPolygon', () => {
	it('turns outline points into a clip path', () => {
		expect(formatPolygon('triangle')).toBe('polygon(50% 0%, 100% 100%, 0% 100%)');
	});
});

describe('formatTileImage', () => {
	const media: ResolvedMedia = {
		src: '/media/large.webp',
		width: 800,
		height: 400,
		sources: [
			{ url: '/media/small.webp', width: 200 },
			{ url: '/media/large.webp', width: 800 }
		]
	};

	it('offers the smallest sufficient variant per pixel density', () => {
		expect(formatTileImage(media, 0.2)).toBe(
			'image-set(url("/media/small.webp") 1x, url("/media/large.webp") 2x)'
		);
	});

	it('escapes characters that would end the address', () => {
		const image = formatTileImage({ src: '/a")\\\n;', width: 10, height: 10 }, 1);

		expect(image).toContain(String.raw`url("/a\22 )\5c \a ;")`);
	});
});
