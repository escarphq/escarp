// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { resolveAutoLayouts, resolveLayouts } from '#lib/features/documents/layout.ts';
import type { DocumentNode, Frames } from '#lib/features/documents/types.ts';
import {
	formatCanvasStyle,
	formatFrameStyle,
	formatGroupStyle,
	listFreeLayoutClasses,
	listGroupLayoutClasses,
	listPlacedClasses
} from './layout-style.ts';

describe('layout styles', () => {
	const layouts = resolveLayouts({
		type: 'article',
		children: [],
		layouts: { wide: { mode: 'free', width: 1200, height: 2400 } }
	});

	it('lists the breakpoints that render a free layout', () => {
		expect(listFreeLayoutClasses(layouts)).toEqual(['free-medium', 'free-wide']);
		expect(listFreeLayoutClasses(resolveLayouts(undefined))).toEqual([]);
	});

	it('declares the canvas of every free breakpoint', () => {
		expect(formatCanvasStyle(layouts)).toBe(
			'--medium-canvas-width: 1200; --medium-canvas-height: 2400; --wide-canvas-width: 1200; --wide-canvas-height: 2400'
		);
	});

	it('declares measured heights and the bottom padding of the canvas', () => {
		const padded = resolveLayouts({
			type: 'article',
			children: [],
			layouts: { compact: { mode: 'free', width: 360, height: 800, paddingBottom: 40 } }
		});

		expect(formatCanvasStyle(padded, { compact: 1200 })).toBe(
			'--compact-canvas-width: 360; --compact-canvas-height: 1200; --compact-canvas-padding: 40'
		);
	});

	it('declares how much of a frame does not count towards the canvas', () => {
		const frames: Frames = { wide: { x: 0, y: 0, width: 10, height: 100, rotation: 90, z: 0 } };

		expect(formatFrameStyle(frames, layouts, { wide: 45 })).toBe(
			'--medium-x: 0; --medium-y: 0; --medium-width: 10; --medium-height: 100; --medium-rotation: 90; --medium-z: 0; ' +
				'--wide-x: 0; --wide-y: 0; --wide-width: 10; --wide-height: 100; --wide-rotation: 90; --wide-z: 0; --wide-trim: 45'
		);
	});

	it('declares inherited frames for medium and rounds the stacking order', () => {
		const frames: Frames = { wide: { x: 10, y: -20, width: 300, height: 40.5, z: 2.4 } };

		expect(formatFrameStyle(frames, layouts)).toBe(
			'--medium-x: 10; --medium-y: -20; --medium-width: 300; --medium-height: 40.5; --medium-rotation: 0; --medium-z: 2; ' +
				'--wide-x: 10; --wide-y: -20; --wide-width: 300; --wide-height: 40.5; --wide-rotation: 0; --wide-z: 2'
		);
	});

	it('declares nothing for frames that are missing or invalid', () => {
		const frames = { wide: { x: '10; color: red', y: 0, width: 1, height: 1, z: 0 } };

		expect(formatFrameStyle(frames as unknown as Frames, layouts)).toBe('');
		expect(formatFrameStyle(undefined, layouts)).toBe('');
	});

	it('marks frames that their container places', () => {
		const frames: Frames = { wide: { x: 0, y: 0, width: 10, height: 10, z: 0 } };

		expect(listPlacedClasses(frames, layouts)).toEqual(['placed-medium', 'placed-wide']);
		expect(listPlacedClasses(undefined, layouts)).toEqual([]);
		expect(listPlacedClasses(frames, {})).toEqual([]);
	});

	it('declares the free and auto layouts of a group', () => {
		const group: DocumentNode = {
			type: 'group',
			children: [],
			layouts: {
				wide: { mode: 'free', width: 400, height: 200 },
				compact: { mode: 'auto', direction: 'column', gap: 12, padding: 0, align: 'end' }
			}
		};
		const free = resolveLayouts(group);
		const auto = resolveAutoLayouts(group);

		expect(listGroupLayoutClasses(free, auto)).toEqual([
			'group-auto-compact',
			'group-free-medium',
			'group-free-wide'
		]);
		expect(formatGroupStyle(free, auto)).toBe(
			'--compact-direction: column; --compact-gap: 12; --compact-padding: 0; --compact-align: flex-end; --compact-item-flex: none; --compact-group-item-size: 100%; ' +
				'--medium-group-width: 400; --medium-group-height: 200; --wide-group-width: 400; --wide-group-height: 200'
		);
	});
});
