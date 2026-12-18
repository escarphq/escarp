// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { Rect } from '../canvas/geometry.ts';
import { alignRects, distributeRects, selectionBounds } from './alignment.ts';

const RECTS = new Map<string, Rect>([
	['a', { x: 0, y: 0, width: 100, height: 50 }],
	['b', { x: 200, y: 100, width: 50, height: 100 }]
]);

const BOUNDS = { x: 0, y: 0, width: 250, height: 200 };

describe('selectionBounds', () => {
	it('encloses every rect', () => {
		expect(selectionBounds(RECTS)).toEqual(BOUNDS);
	});

	it('is undefined without rects', () => {
		expect(selectionBounds(new Map())).toBeUndefined();
	});
});

describe('alignRects', () => {
	it.each([
		['left', { x: 0, y: 0 }, { x: -200, y: 0 }],
		['center', { x: 75, y: 0 }, { x: -100, y: 0 }],
		['right', { x: 150, y: 0 }, { x: 0, y: 0 }],
		['top', { x: 0, y: 0 }, { x: 0, y: -100 }],
		['middle', { x: 0, y: 75 }, { x: 0, y: -50 }],
		['bottom', { x: 0, y: 150 }, { x: 0, y: 0 }]
	] as const)('aligns %s', (alignment, first, second) => {
		const offsets = alignRects(RECTS, BOUNDS, alignment);
		expect(offsets.get('a')).toEqual(first);
		expect(offsets.get('b')).toEqual(second);
	});

	it('aligns a single rect to an artboard', () => {
		const single = new Map([['a', { x: 10, y: 10, width: 100, height: 50 }]]);
		const artboard = { x: 0, y: 0, width: 1200, height: 800 };
		expect(alignRects(single, artboard, 'center').get('a')).toEqual({ x: 540, y: 0 });
		expect(alignRects(single, artboard, 'bottom').get('a')).toEqual({ x: 0, y: 740 });
	});
});

describe('distributeRects', () => {
	const row = new Map<string, Rect>([
		['c', { x: 300, y: 0, width: 100, height: 10 }],
		['a', { x: 0, y: 0, width: 100, height: 10 }],
		['b', { x: 120, y: 0, width: 40, height: 10 }]
	]);

	it('spaces rects evenly between the outermost ones', () => {
		const offsets = distributeRects(row, 'horizontal');
		expect(offsets.get('a')).toEqual({ x: 0, y: 0 });
		expect(offsets.get('b')).toEqual({ x: 60, y: 0 });
		expect(offsets.get('c')).toEqual({ x: 0, y: 0 });
	});

	it('distributes vertically', () => {
		const column = new Map<string, Rect>([
			['a', { x: 0, y: 0, width: 10, height: 20 }],
			['b', { x: 0, y: 30, width: 10, height: 20 }],
			['c', { x: 0, y: 100, width: 10, height: 20 }]
		]);
		expect(distributeRects(column, 'vertical').get('b')).toEqual({ x: 0, y: 20 });
	});

	it('needs at least three rects', () => {
		expect(distributeRects(RECTS, 'horizontal').size).toBe(0);
	});
});
