// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { hasFreeLayout, resolveFrame, resolveLayout, resolveLayouts } from './layout.ts';
import type { Frames } from './types.ts';

const WIDE = { width: 1200, height: 2400 };
const MEDIUM = { width: 800, height: 2000 };
const COMPACT = { width: 360, height: 1600 };

describe('resolveLayout', () => {
	it('uses the wide layout for wide containers', () => {
		expect(resolveLayout({ wide: WIDE, medium: MEDIUM }, 'wide')).toEqual({
			source: 'wide',
			...WIDE
		});
	});

	it('prefers the medium layout and falls back to the wide layout', () => {
		expect(resolveLayout({ wide: WIDE, medium: MEDIUM }, 'medium')).toEqual({
			source: 'medium',
			...MEDIUM
		});
		expect(resolveLayout({ wide: WIDE }, 'medium')).toEqual({ source: 'wide', ...WIDE });
	});

	it('never lets compact containers inherit another layout', () => {
		expect(resolveLayout({ wide: WIDE, medium: MEDIUM }, 'compact')).toBeUndefined();
		expect(resolveLayout({ compact: COMPACT }, 'compact')).toEqual({
			source: 'compact',
			...COMPACT
		});
	});

	it('treats invalid canvases as missing', () => {
		expect(resolveLayout({ wide: { width: 0, height: 100 } }, 'wide')).toBeUndefined();
		expect(resolveLayout({ wide: { width: 1200, height: Infinity } }, 'wide')).toBeUndefined();
		expect(resolveLayout(undefined, 'wide')).toBeUndefined();
	});
});

describe('resolveLayouts', () => {
	it('resolves every breakpoint and reports whether any layout is free', () => {
		expect(resolveLayouts({ wide: WIDE })).toEqual({
			medium: { source: 'wide', ...WIDE },
			wide: { source: 'wide', ...WIDE }
		});
		expect(hasFreeLayout({ wide: WIDE })).toBe(true);
		expect(hasFreeLayout({})).toBe(false);
	});
});

describe('resolveFrame', () => {
	const frames: Frames = {
		wide: { x: 10, y: 20, width: 300, height: 100, z: 2 },
		compact: { x: 'left', y: 0, width: 100, height: 100, z: 1 } as unknown as Frames['compact']
	};

	it('returns the frame of the layout source', () => {
		const layout = resolveLayout({ wide: WIDE }, 'medium');

		expect(layout && resolveFrame(frames, layout)).toEqual(frames.wide);
	});

	it('rejects frames with invalid numbers', () => {
		expect(resolveFrame(frames, { source: 'compact', ...COMPACT })).toBeUndefined();
		expect(resolveFrame(undefined, { source: 'wide', ...WIDE })).toBeUndefined();
	});
});
