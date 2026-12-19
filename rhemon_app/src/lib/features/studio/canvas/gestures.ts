// SPDX-License-Identifier: AGPL-3.0-only

import { canonicalizeFrame } from '#lib/features/documents/layout.ts';
import type { Frame, NodeId } from '#lib/features/documents/types.ts';
import {
	boundingRect,
	measureAngle,
	normalizeRotation,
	snapRotation,
	snapToGrid,
	type Box,
	type Point,
	type Rect
} from './geometry.ts';
import type { ResizeHandle } from './resize.ts';
import {
	collectGuideLines,
	collectSnapLines,
	listGuides,
	mergeSnapLines,
	snapAxis,
	snapMovingRect,
	type Axis,
	type Guide,
	type RulerGuide,
	type SnapLines
} from './snapping.ts';

export interface SnapContext {
	lines: SnapLines;
	threshold: number;
	gridSize: number | undefined;
}

export interface SnappedOffset {
	offset: Point;
	guides: Guide[];
}

export interface SnappedBox {
	box: Box;
	guides: Guide[];
}

export function collectSnapTargets(
	boxes: ReadonlyMap<NodeId, Box>,
	moving: readonly NodeId[],
	canvas: Rect | undefined,
	guides: readonly RulerGuide[]
): SnapLines {
	const targets = [...boxes]
		.filter(([id]) => !moving.includes(id))
		.map(([, box]) => boundingRect(box));
	if (!canvas) return collectSnapLines(targets);
	return mergeSnapLines(collectSnapLines([canvas, ...targets]), collectGuideLines(guides, canvas));
}

export function constrainToAxis(offset: Point): Point {
	return Math.abs(offset.x) >= Math.abs(offset.y) ? { x: offset.x, y: 0 } : { x: 0, y: offset.y };
}

export function snapMoveOffset(bounds: Rect, offset: Point, snap: SnapContext): SnappedOffset {
	const moved = { ...bounds, x: bounds.x + offset.x, y: bounds.y + offset.y };
	const snapped = snapMovingRect(moved, snap.lines, snap);
	return {
		offset: { x: offset.x + snapped.offset.x, y: offset.y + snapped.offset.y },
		guides: snapped.guides
	};
}

function snapEdge(
	box: Box,
	axis: Axis,
	direction: number,
	lines: SnapLines,
	snap: SnapContext
): { box: Box; guides: Guide[] } {
	if (direction === 0) return { box, guides: [] };
	const start = axis === 'x' ? box.x : box.y;
	const size = axis === 'x' ? box.width : box.height;
	const edge = direction < 0 ? start : start + size;
	const found = snapAxis([edge], lines[axis], snap.threshold);
	const offset =
		found?.offset ?? (snap.gridSize === undefined ? 0 : snapToGrid(edge, snap.gridSize) - edge);
	const nextStart = direction < 0 ? start + offset : start;
	const nextSize = direction < 0 ? size - offset : size + offset;
	const next =
		axis === 'x'
			? { ...box, x: nextStart, width: nextSize }
			: { ...box, y: nextStart, height: nextSize };
	return { box: next, guides: listGuides(axis, found, next) };
}

export function snapResizedBox(box: Box, handle: ResizeHandle, snap: SnapContext): SnappedBox {
	if (box.rotation !== 0) return { box, guides: [] };
	const horizontal = snapEdge(box, 'x', handle.x, snap.lines, snap);
	const vertical = snapEdge(horizontal.box, 'y', handle.y, snap.lines, snap);
	return { box: vertical.box, guides: [...horizontal.guides, ...vertical.guides] };
}

export function resizeFrame(frame: Frame, start: Box, box: Box): Frame {
	return canonicalizeFrame({
		...frame,
		x: box.x,
		y: box.y,
		width: box.width,
		height: box.height === start.height ? frame.height : box.height
	});
}

export function rotateFrame(
	frame: Frame,
	center: Point,
	origin: Point,
	pointer: Point,
	snapStep: number | undefined
): Frame {
	const rotation =
		(frame.rotation ?? 0) + measureAngle(center, pointer) - measureAngle(center, origin);
	return canonicalizeFrame({
		...frame,
		rotation:
			snapStep === undefined ? normalizeRotation(rotation) : snapRotation(rotation, snapStep)
	});
}
