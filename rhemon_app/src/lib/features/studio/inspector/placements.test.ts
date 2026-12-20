// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { ResolvedLayouts } from '#lib/features/documents/layout.ts';
import type { DocumentNode } from '#lib/features/documents/types.ts';
import { listPlacements, readLayoutMode } from './placements.ts';

const LAYOUTS: ResolvedLayouts = {
	wide: { source: 'wide', width: 1200, height: 1000, paddingBottom: 0 },
	medium: { source: 'wide', width: 1200, height: 1000, paddingBottom: 0 }
};

const FRAME = { x: 0, y: 0, width: 100, height: 100, z: 0 };

const SHAPE: DocumentNode = {
	type: 'shape',
	shape: 'rectangle',
	fill: '#000000',
	frames: { wide: FRAME }
};
const UNPLACED: DocumentNode = { type: 'shape', shape: 'ellipse', fill: '#000000' };

describe('readLayoutMode', () => {
	it('distinguishes own, inherited and flow layouts', () => {
		expect(readLayoutMode(LAYOUTS, 'wide')).toBe('own');
		expect(readLayoutMode(LAYOUTS, 'medium')).toBe('inherited');
		expect(readLayoutMode(LAYOUTS, 'compact')).toBe('flow');
	});
});

describe('listPlacements', () => {
	it('lists every breakpoint from desktop to mobile', () => {
		expect(listPlacements(LAYOUTS, [SHAPE])).toEqual([
			{ breakpoint: 'wide', status: 'own', source: 'wide', frame: FRAME },
			{ breakpoint: 'medium', status: 'inherited', source: 'wide', frame: FRAME },
			{ breakpoint: 'compact', status: 'flow', source: undefined, frame: undefined }
		]);
	});

	it('reports nodes without a frame', () => {
		expect(listPlacements(LAYOUTS, [UNPLACED])[0].status).toBe('missing');
	});

	it('combines several nodes and hides their frames', () => {
		const [wide, , compact] = listPlacements(LAYOUTS, [SHAPE, UNPLACED]);
		expect(wide).toEqual({ breakpoint: 'wide', status: 'mixed', source: 'wide', frame: undefined });
		expect(compact.status).toBe('flow');
	});

	it('is empty without nodes', () => {
		expect(listPlacements(LAYOUTS, [])).toEqual([]);
	});
});
