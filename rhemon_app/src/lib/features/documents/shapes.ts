// SPDX-License-Identifier: AGPL-3.0-only

import type { ShapeKind } from './types.ts';

export const SHAPE_KINDS: readonly ShapeKind[] = [
	'rectangle',
	'ellipse',
	'triangle',
	'right-triangle',
	'diamond',
	'parallelogram',
	'trapezoid',
	'pentagon',
	'hexagon',
	'octagon',
	'star',
	'arrow',
	'double-arrow',
	'chevron',
	'cross',
	'speech-bubble'
];

const KNOWN_SHAPE_KINDS: ReadonlySet<string> = new Set(SHAPE_KINDS);

export function isShapeKind(shape: unknown): shape is ShapeKind {
	return typeof shape === 'string' && KNOWN_SHAPE_KINDS.has(shape);
}

export type ShapePoint = readonly [x: number, y: number];

export type PolygonKind = Exclude<ShapeKind, 'rectangle' | 'ellipse'>;

export const SHAPE_POINTS: Readonly<Record<PolygonKind, readonly ShapePoint[]>> = {
	triangle: [
		[0.5, 0],
		[1, 1],
		[0, 1]
	],
	'right-triangle': [
		[0, 0],
		[1, 1],
		[0, 1]
	],
	diamond: [
		[0.5, 0],
		[1, 0.5],
		[0.5, 1],
		[0, 0.5]
	],
	parallelogram: [
		[0.25, 0],
		[1, 0],
		[0.75, 1],
		[0, 1]
	],
	trapezoid: [
		[0.25, 0],
		[0.75, 0],
		[1, 1],
		[0, 1]
	],
	pentagon: [
		[0.5, 0],
		[1, 0.382],
		[0.809, 1],
		[0.191, 1],
		[0, 0.382]
	],
	hexagon: [
		[0.25, 0],
		[0.75, 0],
		[1, 0.5],
		[0.75, 1],
		[0.25, 1],
		[0, 0.5]
	],
	octagon: [
		[0.293, 0],
		[0.707, 0],
		[1, 0.293],
		[1, 0.707],
		[0.707, 1],
		[0.293, 1],
		[0, 0.707],
		[0, 0.293]
	],
	star: [
		[0.5, 0],
		[0.618, 0.382],
		[1, 0.382],
		[0.691, 0.618],
		[0.809, 1],
		[0.5, 0.764],
		[0.191, 1],
		[0.309, 0.618],
		[0, 0.382],
		[0.382, 0.382]
	],
	arrow: [
		[0, 0.25],
		[0.6, 0.25],
		[0.6, 0],
		[1, 0.5],
		[0.6, 1],
		[0.6, 0.75],
		[0, 0.75]
	],
	'double-arrow': [
		[0, 0.5],
		[0.3, 0],
		[0.3, 0.25],
		[0.7, 0.25],
		[0.7, 0],
		[1, 0.5],
		[0.7, 1],
		[0.7, 0.75],
		[0.3, 0.75],
		[0.3, 1]
	],
	chevron: [
		[0, 0],
		[0.7, 0],
		[1, 0.5],
		[0.7, 1],
		[0, 1],
		[0.3, 0.5]
	],
	cross: [
		[0.333, 0],
		[0.667, 0],
		[0.667, 0.333],
		[1, 0.333],
		[1, 0.667],
		[0.667, 0.667],
		[0.667, 1],
		[0.333, 1],
		[0.333, 0.667],
		[0, 0.667],
		[0, 0.333],
		[0.333, 0.333]
	],
	'speech-bubble': [
		[0, 0],
		[1, 0],
		[1, 0.75],
		[0.45, 0.75],
		[0.2, 1],
		[0.2, 0.75],
		[0, 0.75]
	]
};
