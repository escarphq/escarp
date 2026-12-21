// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { resolveGradient } from '#lib/features/documents/node-style.ts';
import type { Gradient } from '#lib/features/documents/types.ts';
import {
	addStop,
	changeGradientType,
	findWidestGap,
	moveStop,
	normalizeAngle,
	removeStop,
	reverseStops
} from './gradient-edit.ts';

const GRADIENT: Gradient = {
	type: 'linear',
	angle: 90,
	stops: [
		{ color: '#000000', position: 0 },
		{ color: '#ff0000', position: 0.4 },
		{ color: '#ffffff', position: 1 }
	]
};

function positions({ stops }: Gradient): number[] {
	return stops.map(({ position }) => position);
}

describe('moveStop', () => {
	it('moves a stop between its neighbours', () => {
		const { gradient, index } = moveStop(GRADIENT, 1, 0.75);
		expect(positions(gradient)).toEqual([0, 0.75, 1]);
		expect(index).toBe(1);
	});

	it('reorders stops that pass each other and keeps positions in range', () => {
		const passed = moveStop(GRADIENT, 0, 0.6);
		expect(passed.gradient.stops.map(({ color }) => color)).toEqual([
			'#ff0000',
			'#000000',
			'#ffffff'
		]);
		expect(passed.index).toBe(1);
		expect(positions(moveStop(GRADIENT, 2, -3).gradient)).toEqual([0, 0, 0.4]);
	});
});

describe('addStop', () => {
	it('inserts the color already shown at the position', () => {
		const edit = addStop(GRADIENT, 0.2);
		expect(edit?.index).toBe(1);
		expect(edit?.gradient.stops[1]).toEqual({ color: '#800000', position: 0.2 });
	});

	it('stops at the contract limit', () => {
		const stops = Array.from({ length: 16 }, (_, index) => ({
			color: '#000000',
			position: index / 15
		}));
		expect(addStop({ ...GRADIENT, stops }, 0.5)).toBeUndefined();
	});

	it('suggests the middle of the widest gap', () => {
		expect(findWidestGap(GRADIENT)).toBe(0.7);
	});
});

describe('removeStop', () => {
	it('keeps two stops', () => {
		const removed = removeStop(GRADIENT, 2);
		expect(positions(removed!.gradient)).toEqual([0, 0.4]);
		expect(removed?.index).toBe(1);
		expect(removeStop(removed!.gradient, 0)).toBeUndefined();
	});
});

describe('reverseStops', () => {
	it('mirrors colors and positions', () => {
		const reversed = reverseStops(GRADIENT);
		expect(positions(reversed)).toEqual([0, 0.6, 1]);
		expect(reversed.stops[0].color).toBe('#ffffff');
	});
});

describe('changeGradientType', () => {
	it('keeps stops and unknown fields and stays valid in both directions', () => {
		const radial = changeGradientType({ ...GRADIENT, space: 'oklab' }, 'radial');
		expect(radial).not.toHaveProperty('angle');
		expect(radial).toMatchObject({ type: 'radial', space: 'oklab', stops: GRADIENT.stops });
		expect(resolveGradient(radial)).toBeDefined();
		const linear = changeGradientType(radial, 'linear');
		expect(linear).not.toHaveProperty('radius');
		expect(resolveGradient(linear)).toBeDefined();
	});
});

describe('normalizeAngle', () => {
	it('keeps angles between 0 and 360', () => {
		expect([-90, 0, 360, 450].map(normalizeAngle)).toEqual([270, 0, 360, 90]);
	});
});
