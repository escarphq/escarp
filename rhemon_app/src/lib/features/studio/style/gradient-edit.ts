// SPDX-License-Identifier: AGPL-3.0-only

import { mixColors } from '#lib/features/documents/color-contrast.ts';
import { MAX_GRADIENT_STOPS } from '#lib/features/documents/limits.ts';
import { MIN_GRADIENT_STOPS } from '#lib/features/documents/node-style.ts';
import type { Gradient, GradientStop } from '#lib/features/documents/types.ts';
import { DEFAULT_GRADIENT_END, DEFAULT_GRADIENT_START } from './default-colors.ts';

export interface StopEdit {
	gradient: Gradient;
	index: number;
}

export type GradientType = Gradient['type'];

const POSITION_DIGITS = 3;
const FULL_TURN = 360;
const DEFAULT_ANGLE = 180;
const DEFAULT_CENTER = 0.5;
const DEFAULT_RADIUS = 0.7;

export const DEFAULT_GRADIENT: Gradient = {
	type: 'linear',
	angle: DEFAULT_ANGLE,
	stops: [
		{ color: DEFAULT_GRADIENT_START, position: 0 },
		{ color: DEFAULT_GRADIENT_END, position: 1 }
	]
};

export function toShare(value: number): number {
	return Number(Math.min(Math.max(value, 0), 1).toFixed(POSITION_DIGITS));
}

export function normalizeAngle(angle: number): number {
	return angle === FULL_TURN ? angle : ((Math.round(angle) % FULL_TURN) + FULL_TURN) % FULL_TURN;
}

function insertStop(gradient: Gradient, stop: GradientStop): StopEdit {
	const after = gradient.stops.findIndex(({ position }) => position > stop.position);
	const index = after === -1 ? gradient.stops.length : after;
	return { gradient: { ...gradient, stops: gradient.stops.toSpliced(index, 0, stop) }, index };
}

export function moveStop(gradient: Gradient, index: number, position: number): StopEdit {
	const next = toShare(position);
	const stop = { ...gradient.stops[index], position: next };
	const previous = gradient.stops[index - 1]?.position ?? 0;
	const following = gradient.stops[index + 1]?.position ?? 1;
	if (next >= previous && next <= following) {
		return { gradient: { ...gradient, stops: gradient.stops.with(index, stop) }, index };
	}
	return insertStop({ ...gradient, stops: gradient.stops.toSpliced(index, 1) }, stop);
}

function findColorAt(stops: readonly GradientStop[], position: number): string {
	const after = stops.findIndex((stop) => stop.position > position);
	if (after === 0) return stops[0].color;
	if (after === -1) return stops[stops.length - 1].color;
	const start = stops[after - 1];
	const end = stops[after];
	const share = (position - start.position) / (end.position - start.position);
	return mixColors(start.color, end.color, share);
}

export function canAddStop(gradient: Gradient): boolean {
	return gradient.stops.length < MAX_GRADIENT_STOPS;
}

export function addStop(gradient: Gradient, position: number): StopEdit | undefined {
	if (!canAddStop(gradient)) return undefined;
	const next = toShare(position);
	return insertStop(gradient, { color: findColorAt(gradient.stops, next), position: next });
}

export function findWidestGap(gradient: Gradient): number {
	const positions = [0, ...gradient.stops.map(({ position }) => position), 1];
	let start = 0;
	let widest = 0;
	for (const [index, position] of positions.slice(1).entries()) {
		const width = position - positions[index];
		if (width <= widest) continue;
		widest = width;
		start = positions[index];
	}
	return toShare(start + widest / 2);
}

export function canRemoveStop(gradient: Gradient): boolean {
	return gradient.stops.length > MIN_GRADIENT_STOPS;
}

export function removeStop(gradient: Gradient, index: number): StopEdit | undefined {
	if (!canRemoveStop(gradient)) return undefined;
	const stops = gradient.stops.toSpliced(index, 1);
	return { gradient: { ...gradient, stops }, index: Math.min(index, stops.length - 1) };
}

export function colorStop(gradient: Gradient, index: number, color: string): Gradient {
	const stop = { ...gradient.stops[index], color };
	return { ...gradient, stops: gradient.stops.with(index, stop) };
}

export function reverseStops(gradient: Gradient): Gradient {
	const stops = gradient.stops
		.toReversed()
		.map((stop) => ({ ...stop, position: toShare(1 - stop.position) }));
	return { ...gradient, stops };
}

function omitFields(gradient: Gradient, omitted: readonly string[]): Record<string, unknown> {
	return Object.fromEntries(Object.entries(gradient).filter(([field]) => !omitted.includes(field)));
}

export function changeGradientType(gradient: Gradient, type: GradientType): Gradient {
	if (gradient.type === type) return gradient;
	const { stops } = gradient;
	return type === 'linear'
		? { ...omitFields(gradient, ['x', 'y', 'radius']), type, angle: DEFAULT_ANGLE, stops }
		: {
				...omitFields(gradient, ['angle']),
				type,
				x: DEFAULT_CENTER,
				y: DEFAULT_CENTER,
				radius: DEFAULT_RADIUS,
				stops
			};
}
