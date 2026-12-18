// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { resolveLayouts } from '#lib/features/documents/layout.ts';
import type { Frames } from '#lib/features/documents/types.ts';
import { formatCanvasStyle, formatFrameStyle, listFreeLayoutClasses } from './layout-style.ts';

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
});
