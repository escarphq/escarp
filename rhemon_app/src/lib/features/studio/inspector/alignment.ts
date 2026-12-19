// SPDX-License-Identifier: AGPL-3.0-only

import type { NodeId } from '#lib/features/documents/types.ts';
import { unionRects, type Point, type Rect } from '../canvas/geometry.ts';

export type Alignment = 'left' | 'center' | 'right' | 'top' | 'middle' | 'bottom';
export type DistributionAxis = 'horizontal' | 'vertical';

const HORIZONTAL_ALIGNMENTS: ReadonlySet<Alignment> = new Set(['left', 'center', 'right']);

export const MIN_DISTRIBUTED_COUNT = 3;

function alignedStart(rect: Rect, target: Rect, alignment: Alignment): number {
	switch (alignment) {
		case 'left':
			return target.x;
		case 'center':
			return target.x + (target.width - rect.width) / 2;
		case 'right':
			return target.x + target.width - rect.width;
		case 'top':
			return target.y;
		case 'middle':
			return target.y + (target.height - rect.height) / 2;
		case 'bottom':
			return target.y + target.height - rect.height;
	}
}

export function alignRects(
	rects: ReadonlyMap<NodeId, Rect>,
	target: Rect,
	alignment: Alignment
): Map<NodeId, Point> {
	const horizontal = HORIZONTAL_ALIGNMENTS.has(alignment);
	const offsets = new Map<NodeId, Point>();
	for (const [id, rect] of rects) {
		const start = alignedStart(rect, target, alignment);
		offsets.set(id, horizontal ? { x: start - rect.x, y: 0 } : { x: 0, y: start - rect.y });
	}
	return offsets;
}

export function selectionBounds(rects: ReadonlyMap<NodeId, Rect>): Rect | undefined {
	return unionRects([...rects.values()]);
}

export function distributeRects(
	rects: ReadonlyMap<NodeId, Rect>,
	axis: DistributionAxis
): Map<NodeId, Point> {
	const offsets = new Map<NodeId, Point>();
	const bounds = selectionBounds(rects);
	if (!bounds || rects.size < MIN_DISTRIBUTED_COUNT) return offsets;
	const start = axis === 'horizontal' ? 'x' : 'y';
	const size = axis === 'horizontal' ? 'width' : 'height';
	const sorted = [...rects].sort(([, a], [, b]) => a[start] - b[start] || a[size] - b[size]);
	const occupied = sorted.reduce((total, [, rect]) => total + rect[size], 0);
	const gap = (bounds[size] - occupied) / (sorted.length - 1);
	let cursor = bounds[start];
	for (const [id, rect] of sorted) {
		const delta = cursor - rect[start];
		offsets.set(id, axis === 'horizontal' ? { x: delta, y: 0 } : { x: 0, y: delta });
		cursor += rect[size] + gap;
	}
	return offsets;
}
