// SPDX-License-Identifier: AGPL-3.0-only

import type { PathHandle, PathPoint } from '#lib/features/documents/types.ts';
import { rectFromPoints, type Point, type Rect } from '../canvas/geometry.ts';

type Curve = readonly [Point, Point, Point, Point];

export interface PathLocation {
	segment: number;
	t: number;
	point: Point;
	distance: number;
}

const COORDINATE_PRECISION = 100;
const SEGMENT_SAMPLES = 24;
const REFINEMENT_STEPS = 12;
const SMOOTH_TOLERANCE = 0.02;
const SMOOTH_HANDLE_RATIO = 1 / 3;
const ZERO: Point = { x: 0, y: 0 };

export function roundCoordinate(value: number): number {
	return Math.round(value * COORDINATE_PRECISION) / COORDINATE_PRECISION + 0;
}

function roundPoint<Value extends Point>(point: Value): Value {
	return { ...point, x: roundCoordinate(point.x), y: roundCoordinate(point.y) };
}

export function roundPathPoint(point: PathPoint): PathPoint {
	const rounded = roundPoint(point);
	if (rounded.in) rounded.in = roundPoint(rounded.in);
	if (rounded.out) rounded.out = roundPoint(rounded.out);
	return rounded;
}

function add(a: Point, b: Point): Point {
	return { x: a.x + b.x, y: a.y + b.y };
}

function subtract(a: Point, b: Point): Point {
	return { x: a.x - b.x, y: a.y - b.y };
}

function interpolate(a: Point, b: Point, t: number): Point {
	return { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t };
}

export function distanceBetween(a: Point, b: Point): number {
	return Math.hypot(a.x - b.x, a.y - b.y);
}

export function countSegments(points: readonly PathPoint[], closed: boolean): number {
	return closed ? points.length : points.length - 1;
}

function readCurve(points: readonly PathPoint[], segment: number): Curve {
	const start = points[segment];
	const end = points[(segment + 1) % points.length];
	return [start, add(start, start.out ?? ZERO), add(end, end.in ?? ZERO), end];
}

function evaluate([start, first, second, end]: Curve, t: number): Point {
	const u = 1 - t;
	const a = u * u * u;
	const b = 3 * u * u * t;
	const c = 3 * u * t * t;
	const d = t * t * t;
	return {
		x: a * start.x + b * first.x + c * second.x + d * end.x,
		y: a * start.y + b * first.y + c * second.y + d * end.y
	};
}

function findExtrema(p0: number, p1: number, p2: number, p3: number): number[] {
	const a = p3 - 3 * p2 + 3 * p1 - p0;
	const b = 2 * (p2 - 2 * p1 + p0);
	const c = p1 - p0;
	const discriminant = b * b - 4 * a * c;
	if (discriminant < 0) return [];
	const q = -(b + (b < 0 ? -1 : 1) * Math.sqrt(discriminant)) / 2;
	return [q / a, c / q].filter((t) => t > 0 && t < 1);
}

function listExtremePoints(curve: Curve): Point[] {
	const [start, first, second, end] = curve;
	const ts = [
		...findExtrema(start.x, first.x, second.x, end.x),
		...findExtrema(start.y, first.y, second.y, end.y)
	];
	return [start, ...ts.map((t) => evaluate(curve, t)), end];
}

export function measurePathBounds(points: readonly PathPoint[], closed: boolean): Rect {
	const extremes: Point[] = [];
	for (let segment = 0; segment < countSegments(points, closed); segment += 1) {
		extremes.push(...listExtremePoints(readCurve(points, segment)));
	}
	return rectFromPoints(extremes);
}

function locateOnCurve(curve: Curve, segment: number, target: Point): PathLocation {
	const locate = (t: number): PathLocation => {
		const point = evaluate(curve, t);
		return { segment, t, point, distance: distanceBetween(point, target) };
	};
	const closer = (a: PathLocation, b: PathLocation) => (b.distance < a.distance ? b : a);
	let nearest = locate(0);
	for (let step = 1; step <= SEGMENT_SAMPLES; step += 1) {
		nearest = closer(nearest, locate(step / SEGMENT_SAMPLES));
	}
	let span = 1 / SEGMENT_SAMPLES;
	for (let step = 0; step < REFINEMENT_STEPS; step += 1) {
		const { t } = nearest;
		nearest = closer(nearest, locate(Math.max(t - span, 0)));
		nearest = closer(nearest, locate(Math.min(t + span, 1)));
		span /= 2;
	}
	return nearest;
}

export function locateOnPath(
	points: readonly PathPoint[],
	closed: boolean,
	target: Point
): PathLocation | undefined {
	let nearest: PathLocation | undefined;
	for (let segment = 0; segment < countSegments(points, closed); segment += 1) {
		const location = locateOnCurve(readCurve(points, segment), segment, target);
		if (!nearest || location.distance < nearest.distance) nearest = location;
	}
	return nearest;
}

export function isInsidePath(points: readonly PathPoint[], target: Point): boolean {
	let winding = 0;
	for (let segment = 0; segment < points.length; segment += 1) {
		const curve = readCurve(points, segment);
		let start = evaluate(curve, 0);
		for (let step = 1; step <= SEGMENT_SAMPLES; step += 1) {
			const end = evaluate(curve, step / SEGMENT_SAMPLES);
			const side =
				(end.x - start.x) * (target.y - start.y) - (target.x - start.x) * (end.y - start.y);
			if (start.y <= target.y && end.y > target.y && side > 0) winding += 1;
			if (start.y > target.y && end.y <= target.y && side < 0) winding -= 1;
			start = end;
		}
	}
	return winding !== 0;
}

function withHandle(point: PathPoint, side: 'in' | 'out', handle: Point | undefined): PathPoint {
	const next = { ...point };
	if (!handle || (handle.x === 0 && handle.y === 0)) delete next[side];
	else next[side] = { ...point[side], x: handle.x, y: handle.y } satisfies PathHandle;
	return next;
}

export function insertPathPoint(
	points: readonly PathPoint[],
	{ segment, t }: Pick<PathLocation, 'segment' | 't'>
): PathPoint[] {
	const endIndex = (segment + 1) % points.length;
	const start = points[segment];
	const end = points[endIndex];
	const curve = readCurve(points, segment);
	const point = evaluate(curve, t);
	const next = [...points];
	if (!start.out && !end.in) {
		next.splice(segment + 1, 0, { x: point.x, y: point.y });
		return next;
	}
	const [p0, p1, p2, p3] = curve;
	const first = interpolate(p0, p1, t);
	const middle = interpolate(p1, p2, t);
	const last = interpolate(p2, p3, t);
	const left = interpolate(first, middle, t);
	const right = interpolate(middle, last, t);
	next[segment] = withHandle(start, 'out', subtract(first, p0));
	next[endIndex] = withHandle(next[endIndex], 'in', subtract(last, p3));
	next.splice(segment + 1, 0, {
		x: point.x,
		y: point.y,
		in: { ...subtract(left, point) },
		out: { ...subtract(right, point) }
	});
	return next;
}

export function movePathPoint(
	points: readonly PathPoint[],
	index: number,
	position: Point
): PathPoint[] {
	return points.with(index, { ...points[index], x: position.x, y: position.y });
}

export function isSmoothPoint(point: PathPoint): boolean {
	if (!point.in || !point.out) return false;
	const lengths = Math.hypot(point.in.x, point.in.y) * Math.hypot(point.out.x, point.out.y);
	if (lengths === 0) return false;
	const cross = point.in.x * point.out.y - point.in.y * point.out.x;
	const dot = point.in.x * point.out.x + point.in.y * point.out.y;
	return dot < 0 && Math.abs(cross) / lengths < SMOOTH_TOLERANCE;
}

export function movePathHandle(
	points: readonly PathPoint[],
	index: number,
	side: 'in' | 'out',
	position: Point,
	keepSmooth: boolean
): PathPoint[] {
	const point = points[index];
	const handle = subtract(position, point);
	const moved = withHandle(point, side, handle);
	const opposite = side === 'in' ? 'out' : 'in';
	const length = Math.hypot(handle.x, handle.y);
	const other = point[opposite];
	if (!keepSmooth || !other || length === 0) return points.with(index, moved);
	const ratio = -Math.hypot(other.x, other.y) / length;
	return points.with(
		index,
		withHandle(moved, opposite, { x: handle.x * ratio, y: handle.y * ratio })
	);
}

export function sharpenPathPoint(points: readonly PathPoint[], index: number): PathPoint[] {
	return points.with(
		index,
		withHandle(withHandle(points[index], 'in', undefined), 'out', undefined)
	);
}

export function smoothPathPoint(
	points: readonly PathPoint[],
	closed: boolean,
	index: number
): PathPoint[] {
	const point = points[index];
	const previous = closed || index > 0 ? points.at(index - 1) : undefined;
	const next =
		closed || index < points.length - 1 ? points[(index + 1) % points.length] : undefined;
	const direction = subtract(next ?? point, previous ?? point);
	const length = Math.hypot(direction.x, direction.y);
	if (length === 0) return [...points];
	const reach = (neighbor: Point) =>
		(distanceBetween(point, neighbor) * SMOOTH_HANDLE_RATIO) / length;
	const scaled = (ratio: number) => ({ x: direction.x * ratio, y: direction.y * ratio });
	const incoming = previous && scaled(-reach(previous));
	const outgoing = next && scaled(reach(next));
	return points.with(index, withHandle(withHandle(point, 'in', incoming), 'out', outgoing));
}

export function transformPathPoints(
	points: readonly PathPoint[],
	mapPoint: (point: Point) => Point,
	mapVector: (vector: Point) => Point
): PathPoint[] {
	return points.map((point) => {
		const mapped: PathPoint = { ...point, ...mapPoint(point) };
		if (point.in) mapped.in = { ...point.in, ...mapVector(point.in) };
		if (point.out) mapped.out = { ...point.out, ...mapVector(point.out) };
		return mapped;
	});
}
