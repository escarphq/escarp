// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { Frame } from '#lib/features/documents/types.ts';
import { MIN_FRAME_SIZE, readSharedValue, setFrameField } from './frame-fields.ts';

const FRAME: Frame = { x: 10, y: 20, width: 200, height: 100, z: 1 };

describe('readSharedValue', () => {
	it('returns the value shared by every frame', () => {
		expect(readSharedValue([FRAME, { ...FRAME, y: 40 }], 'x')).toEqual({ value: 10, mixed: false });
	});

	it('reports differing values as mixed', () => {
		expect(readSharedValue([FRAME, { ...FRAME, y: 40 }], 'y')).toEqual({
			value: undefined,
			mixed: true
		});
	});

	it('treats a missing rotation as zero', () => {
		expect(readSharedValue([FRAME, { ...FRAME, rotation: 0 }], 'rotation')).toEqual({
			value: 0,
			mixed: false
		});
	});

	it('has no value without frames', () => {
		expect(readSharedValue([], 'width')).toEqual({ value: undefined, mixed: false });
	});
});

describe('setFrameField', () => {
	it('sets a position without touching the size', () => {
		expect(setFrameField(FRAME, 'x', 64)).toEqual({ ...FRAME, x: 64 });
	});

	it('keeps the size above the minimum', () => {
		expect(setFrameField(FRAME, 'width', -5).width).toBe(MIN_FRAME_SIZE);
	});

	it('scales the other side when proportions are kept', () => {
		expect(setFrameField(FRAME, 'width', 300, true)).toEqual({ ...FRAME, width: 300, height: 150 });
		expect(setFrameField(FRAME, 'height', 50, true)).toEqual({ ...FRAME, width: 100, height: 50 });
	});

	it('changes only one side without kept proportions', () => {
		expect(setFrameField(FRAME, 'height', 50)).toEqual({ ...FRAME, height: 50 });
	});

	it('sets the rotation', () => {
		expect(setFrameField(FRAME, 'rotation', 45).rotation).toBe(45);
	});
});
