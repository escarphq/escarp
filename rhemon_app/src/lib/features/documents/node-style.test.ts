// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import {
	acceptsBackgroundColor,
	acceptsStyleGroup,
	resolveGradient,
	resolveNodeStyle
} from './node-style.ts';
import type { DocumentNode } from './types.ts';

const STOPS = [
	{ color: '#000000', position: 0 },
	{ color: '#ffffff', position: 1 }
];

function createText(style: unknown): DocumentNode {
	return { type: 'text', blocks: [], style };
}

describe('resolveNodeStyle', () => {
	it('keeps valid values and fills in defaults', () => {
		const style = resolveNodeStyle(
			createText({
				typography: { font: 'serif', size: 24, weight: 700, color: '#112233' },
				background: { image: { media: 'asset', fit: 'tile' } },
				border: { color: '#445566', width: 2 },
				radius: 8,
				shadows: [{ x: 1, y: 2, blur: 3, color: '#00000080' }]
			})
		);

		expect(style.typography).toMatchObject({ font: 'serif', size: 24, weight: 700 });
		expect(style.background?.image).toEqual({
			media: 'asset',
			fit: 'tile',
			x: 0.5,
			y: 0.5,
			scale: 1,
			opacity: 1
		});
		expect(style.border).toEqual({ color: '#445566', width: 2, line: 'solid' });
		expect(style).toMatchObject({ radius: 8, padding: 0 });
		expect(style.shadows).toEqual([{ x: 1, y: 2, blur: 3, spread: 0, color: '#00000080' }]);
	});

	it('ignores values outside the contract one by one', () => {
		const style = resolveNodeStyle(
			createText({
				typography: { font: 'Comic Sans', size: 401, weight: 450, lineHeight: 1.5 },
				background: { color: 'red; background: url(x)' },
				border: { color: '#445566', width: 0 },
				radius: -1,
				padding: Number.NaN,
				shadows: [{ x: 501, y: 0, blur: 0, color: '#000000' }, 'none']
			})
		);

		expect(style.typography).toMatchObject({
			font: undefined,
			size: undefined,
			weight: undefined,
			lineHeight: 1.5
		});
		expect(style).toMatchObject({
			background: undefined,
			border: undefined,
			radius: 0,
			padding: 0,
			shadows: []
		});
	});

	it('only reads the groups a node type accepts', () => {
		const style = { typography: { size: 20 }, border: { color: '#000000', width: 1 }, padding: 4 };
		const figure = resolveNodeStyle({ type: 'figure', media: 'asset', alt: '', style });

		expect(figure.typography).toBeUndefined();
		expect(figure.padding).toBe(0);
		expect(figure.border?.width).toBe(1);
		expect(resolveNodeStyle({ type: 'widget', style }).border).toBeUndefined();
	});

	it('rounds only rectangles and never colors a shape through its background', () => {
		const rectangle: DocumentNode = { type: 'shape', shape: 'rectangle', fill: '#000000' };
		const star: DocumentNode = { type: 'shape', shape: 'star', fill: '#000000' };

		expect(acceptsStyleGroup(rectangle, 'radius')).toBe(true);
		expect(acceptsStyleGroup(star, 'radius')).toBe(false);
		expect(acceptsBackgroundColor(star)).toBe(false);
	});
});

describe('resolveGradient', () => {
	it('accepts linear and radial gradients', () => {
		expect(resolveGradient({ type: 'linear', angle: 360, stops: STOPS })).toMatchObject({
			angle: 360
		});
		expect(resolveGradient({ type: 'radial', x: 0, y: 1, radius: 4, stops: STOPS })).toMatchObject({
			radius: 4
		});
	});

	it.each([
		['too few stops', { type: 'linear', angle: 0, stops: STOPS.slice(1) }],
		['falling positions', { type: 'linear', angle: 0, stops: STOPS.toReversed() }],
		['an empty radius', { type: 'radial', x: 0, y: 0, radius: 0, stops: STOPS }],
		['an unknown type', { type: 'conic', angle: 0, stops: STOPS }]
	])('rejects %s', (_problem, gradient) => {
		expect(resolveGradient(gradient)).toBeUndefined();
	});
});
