// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import {
	canonicalizeFrame,
	hasFreeLayout,
	readLayouts,
	resolveFrame,
	resolveLayout,
	resolveLayouts
} from './layout.ts';
import type { DocumentNode, Frames, Layouts } from './types.ts';

const WIDE = { mode: 'free', width: 1200, height: 2400 } as const;
const MEDIUM = { mode: 'free', width: 800, height: 2000 } as const;
const COMPACT = { mode: 'free', width: 360, height: 1600 } as const;
const STACK = { mode: 'stack', direction: 'column' };

function article(layouts?: Layouts): DocumentNode {
	return { type: 'article', children: [], layouts };
}

describe('readLayouts', () => {
	it('reads layouts only from layout containers', () => {
		const layouts = { wide: WIDE };

		expect(readLayouts(article(layouts))).toBe(layouts);
		expect(readLayouts({ type: 'section', children: [], layouts })).toBeUndefined();
		expect(readLayouts({ type: 'group', children: [], layouts })).toBeUndefined();
		expect(readLayouts(undefined)).toBeUndefined();
	});
});

describe('resolveLayout', () => {
	it('uses the own wide layout for wide containers', () => {
		expect(resolveLayout(article({ wide: WIDE, medium: MEDIUM }), 'wide')).toEqual({
			source: 'wide',
			width: 1200,
			height: 2400
		});
	});

	it('prefers the own medium layout and falls back to the wide layout', () => {
		expect(resolveLayout(article({ wide: WIDE, medium: MEDIUM }), 'medium')).toEqual({
			source: 'medium',
			width: 800,
			height: 2000
		});
		expect(resolveLayout(article({ wide: WIDE }), 'medium')).toEqual({
			source: 'wide',
			width: 1200,
			height: 2400
		});
	});

	it('never lets compact containers inherit another layout', () => {
		expect(resolveLayout(article({ wide: WIDE, medium: MEDIUM }), 'compact')).toBeUndefined();
		expect(resolveLayout(article({ compact: COMPACT }), 'compact')).toEqual({
			source: 'compact',
			width: 360,
			height: 1600
		});
	});

	it('renders unknown modes as flow without falling back', () => {
		expect(resolveLayout(article({ wide: STACK }), 'wide')).toBeUndefined();
		expect(resolveLayout(article({ wide: WIDE, medium: STACK }), 'medium')).toBeUndefined();
		expect(resolveLayout(article({ wide: STACK }), 'medium')).toBeUndefined();
	});

	it('treats invalid free canvases as flow', () => {
		expect(resolveLayout(article({ wide: { ...WIDE, width: 0 } }), 'wide')).toBeUndefined();
		expect(resolveLayout(article({ wide: { ...WIDE, height: Infinity } }), 'wide')).toBeUndefined();
		expect(
			resolveLayout(
				article({ wide: { width: 1200, height: 2400 } as unknown as typeof WIDE }),
				'wide'
			)
		).toBeUndefined();
		expect(resolveLayout(article(), 'wide')).toBeUndefined();
	});
});

describe('resolveLayouts', () => {
	it('resolves every breakpoint and reports whether any layout is free', () => {
		expect(resolveLayouts(article({ wide: WIDE }))).toEqual({
			medium: { source: 'wide', width: 1200, height: 2400 },
			wide: { source: 'wide', width: 1200, height: 2400 }
		});
		expect(hasFreeLayout(article({ wide: WIDE }))).toBe(true);
		expect(hasFreeLayout(article({ wide: STACK }))).toBe(false);
		expect(hasFreeLayout(article())).toBe(false);
	});
});

describe('resolveFrame', () => {
	const frames: Frames = {
		wide: { x: 10, y: 20, width: 300, height: 100, z: 2 },
		compact: { x: 'left', y: 0, width: 100, height: 100, z: 1 } as unknown as Frames['compact']
	};

	it('returns the frame of the layout source', () => {
		const layout = resolveLayout(article({ wide: WIDE }), 'medium');

		expect(layout && resolveFrame(frames, layout)).toEqual(frames.wide);
	});

	it('rejects frames with invalid numbers', () => {
		expect(resolveFrame(frames, { source: 'compact', width: 360, height: 1600 })).toBeUndefined();
		expect(resolveFrame(undefined, { source: 'wide', width: 1200, height: 2400 })).toBeUndefined();
	});
});

describe('canonicalizeFrame', () => {
	it('rounds frame values to integers and keeps unknown fields', () => {
		expect(
			canonicalizeFrame({
				x: 10.4,
				y: -3.6,
				width: 99.5,
				height: 40,
				z: 2,
				rotation: 14.6,
				tint: 'x'
			})
		).toEqual({ x: 10, y: -4, width: 100, height: 40, z: 2, rotation: 15, tint: 'x' });
	});

	it('omits a zero rotation', () => {
		expect(canonicalizeFrame({ x: 0, y: 0, width: 1, height: 1, z: 0, rotation: 0.3 })).toEqual({
			x: 0,
			y: 0,
			width: 1,
			height: 1,
			z: 0
		});
	});
});
