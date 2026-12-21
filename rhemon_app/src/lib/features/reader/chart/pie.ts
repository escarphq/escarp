// SPDX-License-Identifier: AGPL-3.0-only

import type { ChartValue } from '#lib/features/documents/charts.ts';
import { spreadLabels } from './label-layout.ts';

export interface Slice {
	category: number;
	value: number;
	share: number;
	start: number;
	end: number;
}

export interface SliceLabel {
	slice: Slice;
	side: 'left' | 'right';
	position: number;
	leader: string;
}

export const PIE_RADIUS = 42;

const CENTER = 50;
const FULL_TURN = 2 * Math.PI;
const LABEL_RADIUS = PIE_RADIUS * 0.68;
const LEADER_START = PIE_RADIUS + 1;
const LEADER_BEND = PIE_RADIUS + 4;
const LABEL_GAP = 9;
const COORDINATE_DECIMALS = 2;

function format(value: number): number {
	return Number(value.toFixed(COORDINATE_DECIMALS)) + 0;
}

function locate(angle: number, radius: number) {
	return {
		x: format(CENTER + radius * Math.sin(angle)),
		y: format(CENTER - radius * Math.cos(angle))
	};
}

function middle(slice: Slice): number {
	return (slice.start + slice.end) / 2;
}

export function layoutSlices(values: readonly ChartValue[]): Slice[] {
	const largest = Math.max(...values.map((value) => value ?? 0));
	const sum = values.reduce<number>((total, value) => total + (value ?? 0) / largest, 0);
	let turned = 0;
	return values.flatMap((value, category) => {
		if (value === null) return [];
		const share = value / largest / sum;
		const start = turned * FULL_TURN;
		turned += share;
		return [{ category, value, share, start, end: turned * FULL_TURN }];
	});
}

export function formatSlicePath({ start, end, share }: Slice): string {
	const from = locate(start, PIE_RADIUS);
	const half = locate((start + end) / 2, PIE_RADIUS);
	const to = locate(end, PIE_RADIUS);
	const arc = `A${PIE_RADIUS} ${PIE_RADIUS} 0 0 1`;
	const edge = `${from.x} ${from.y}${arc}${half.x} ${half.y}${arc}${to.x} ${to.y}Z`;
	return share >= 1 ? `M${edge}` : `M${CENTER} ${CENTER}L${edge}`;
}

export function locateSliceLabel(slice: Slice) {
	return slice.share >= 1 ? { x: CENTER, y: CENTER } : locate(middle(slice), LABEL_RADIUS);
}

export function placeSliceLabels(slices: readonly Slice[]): SliceLabel[] {
	return (['right', 'left'] as const).flatMap((side) => {
		const own = slices.filter(
			(slice) => slice.share > 0 && middle(slice) < Math.PI === (side === 'right')
		);
		const positions = spreadLabels(
			own.map((slice) => locate(middle(slice), LEADER_BEND).y),
			LABEL_GAP
		);
		return own.map((slice, index) => {
			const from = locate(middle(slice), LEADER_START);
			const bend = locate(middle(slice), LEADER_BEND);
			const position = format(positions[index]);
			const edge = side === 'right' ? 100 : 0;
			return {
				slice,
				side,
				position,
				leader: `M${from.x} ${from.y}L${bend.x} ${bend.y}L${edge} ${position}`
			};
		});
	});
}
