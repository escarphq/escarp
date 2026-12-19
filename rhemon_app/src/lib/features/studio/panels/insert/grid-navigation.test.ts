// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { findNextItem, type ItemBox } from './grid-navigation.ts';

const ROW = 24;
const TILE = 72;

function cell(column: number, top: number, width: number, height: number): ItemBox {
	return { left: column * (width + 4), top, width, height };
}

const boxes: ItemBox[] = [
	cell(0, 0, 90, ROW),
	cell(1, 0, 90, ROW),
	cell(0, ROW, 90, ROW),
	cell(0, 60, 90, TILE),
	cell(1, 60, 90, TILE),
	cell(2, 60, 90, TILE),
	cell(0, 140, 90, TILE)
];

describe('findNextItem', () => {
	it('moves through items in reading order horizontally', () => {
		expect(findNextItem(boxes, 1, 'ArrowRight')).toBe(2);
		expect(findNextItem(boxes, 0, 'ArrowLeft')).toBe(0);
		expect(findNextItem(boxes, 6, 'ArrowRight')).toBe(6);
	});

	it('moves to the nearest item in the next row, across groups of different sizes', () => {
		expect(findNextItem(boxes, 1, 'ArrowDown')).toBe(2);
		expect(findNextItem(boxes, 2, 'ArrowDown')).toBe(3);
		expect(findNextItem(boxes, 5, 'ArrowDown')).toBe(6);
		expect(findNextItem(boxes, 5, 'ArrowUp')).toBe(2);
		expect(findNextItem(boxes, 4, 'ArrowUp')).toBe(2);
		expect(findNextItem(boxes, 2, 'ArrowUp')).toBe(0);
	});

	it('stays at the edges and jumps with Home and End', () => {
		expect(findNextItem(boxes, 0, 'ArrowUp')).toBe(0);
		expect(findNextItem(boxes, 6, 'ArrowDown')).toBe(6);
		expect(findNextItem(boxes, 3, 'Home')).toBe(0);
		expect(findNextItem(boxes, 3, 'End')).toBe(6);
	});

	it('ignores other keys and empty grids', () => {
		expect(findNextItem(boxes, 0, 'Enter')).toBeUndefined();
		expect(findNextItem([], 0, 'ArrowDown')).toBeUndefined();
	});
});
