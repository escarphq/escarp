// SPDX-License-Identifier: AGPL-3.0-only

import { snapToGrid, type Point, type Rect } from './geometry.ts';

export type Axis = 'x' | 'y';

export interface SnapLine {
	position: number;
	start: number;
	end: number;
}

export interface Guide {
	axis: Axis;
	position: number;
	start: number;
	end: number;
}

export interface RulerGuide {
	axis: Axis;
	position: number;
}

export interface SnapLines {
	x: readonly SnapLine[];
	y: readonly SnapLine[];
}

export interface AxisSnap {
	offset: number;
	lines: readonly SnapLine[];
}

const ALIGNMENT_TOLERANCE = 0.5;

export interface SnapOptions {
	threshold: number;
	gridSize: number | undefined;
}

export interface RectSnap {
	offset: Point;
	guides: Guide[];
}

export function listRectLines(rect: Rect, axis: Axis): number[] {
	const start = axis === 'x' ? rect.x : rect.y;
	const size = axis === 'x' ? rect.width : rect.height;
	return [start, start + size / 2, start + size];
}

function extentAcross(rect: Rect, axis: Axis): { start: number; end: number } {
	return axis === 'x'
		? { start: rect.y, end: rect.y + rect.height }
		: { start: rect.x, end: rect.x + rect.width };
}

export function collectSnapLines(targets: readonly Rect[]): SnapLines {
	const collect = (axis: Axis) =>
		targets.flatMap((target) =>
			listRectLines(target, axis).map((position) => ({ position, ...extentAcross(target, axis) }))
		);
	return { x: collect('x'), y: collect('y') };
}

export function collectGuideLines(guides: readonly RulerGuide[], canvas: Rect): SnapLines {
	const collect = (axis: Axis) =>
		guides
			.filter((guide) => guide.axis === axis)
			.map((guide) => ({ position: guide.position, ...extentAcross(canvas, axis) }));
	return { x: collect('x'), y: collect('y') };
}

export function mergeSnapLines(first: SnapLines, second: SnapLines): SnapLines {
	return { x: [...first.x, ...second.x], y: [...first.y, ...second.y] };
}

export function snapAxis(
	positions: readonly number[],
	lines: readonly SnapLine[],
	threshold: number
): AxisSnap | undefined {
	let best: number | undefined;
	for (const position of positions) {
		for (const line of lines) {
			const offset = line.position - position;
			if (
				Math.abs(offset) <= threshold &&
				(best === undefined || Math.abs(offset) < Math.abs(best))
			) {
				best = offset;
			}
		}
	}
	if (best === undefined) return undefined;
	const offset = best;
	const snapped = positions.map((position) => position + offset);
	return {
		offset,
		lines: lines.filter((line) =>
			snapped.some((position) => Math.abs(line.position - position) <= ALIGNMENT_TOLERANCE)
		)
	};
}

export function listGuides(axis: Axis, snap: AxisSnap | undefined, moving: Rect): Guide[] {
	if (!snap) return [];
	const movingExtent = extentAcross(moving, axis);
	const guides = new Map<number, Guide>();
	for (const line of snap.lines) {
		const guide = guides.get(line.position);
		guides.set(line.position, {
			axis,
			position: line.position,
			start: Math.min(line.start, movingExtent.start, guide?.start ?? Infinity),
			end: Math.max(line.end, movingExtent.end, guide?.end ?? -Infinity)
		});
	}
	return [...guides.values()];
}

function snapAxisOffset(rect: Rect, axis: Axis, lines: readonly SnapLine[], options: SnapOptions) {
	const snap = snapAxis(listRectLines(rect, axis), lines, options.threshold);
	if (snap || options.gridSize === undefined) return snap;
	const start = axis === 'x' ? rect.x : rect.y;
	return { offset: snapToGrid(start, options.gridSize) - start, lines: [] };
}

export function snapMovingRect(moving: Rect, lines: SnapLines, options: SnapOptions): RectSnap {
	const x = snapAxisOffset(moving, 'x', lines.x, options);
	const y = snapAxisOffset(moving, 'y', lines.y, options);
	const offset = { x: x?.offset ?? 0, y: y?.offset ?? 0 };
	const snapped = { ...moving, x: moving.x + offset.x, y: moving.y + offset.y };
	return { offset, guides: [...listGuides('x', x, snapped), ...listGuides('y', y, snapped)] };
}
