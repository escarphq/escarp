// SPDX-License-Identifier: AGPL-3.0-only

import { MAX_PATH_POINTS } from '#lib/features/documents/paths.ts';
import type { PathPoint } from '#lib/features/documents/types.ts';
import type { Point } from '../canvas/geometry.ts';
import { distanceBetween } from './path-geometry.ts';

type Curve = [Point, Point, Point, Point];

interface Run {
	first: number;
	last: number;
	startTangent: Point;
	endTangent: Point;
}

const REPARAMETERIZATIONS = 4;
const TANGENT_REACH = 2;
const CHORD_HANDLE_RATIO = 1 / 3;
const MIN_HANDLE_RATIO = 1e-6;
const REPARAMETERIZE_ERROR_FACTOR = 16;
const GAP_SAMPLES = 4;
const GAP_BULGE_RATIO = 1 / 4;

function add(a: Point, b: Point): Point {
	return { x: a.x + b.x, y: a.y + b.y };
}

function subtract(a: Point, b: Point): Point {
	return { x: a.x - b.x, y: a.y - b.y };
}

function scale(point: Point, factor: number): Point {
	return { x: point.x * factor, y: point.y * factor };
}

function dot(a: Point, b: Point): number {
	return a.x * b.x + a.y * b.y;
}

function normalize(point: Point): Point {
	const length = Math.hypot(point.x, point.y);
	return length === 0 ? { x: 0, y: 0 } : scale(point, 1 / length);
}

function bernstein(t: number): [number, number, number, number] {
	const u = 1 - t;
	return [u * u * u, 3 * u * u * t, 3 * u * t * t, t * t * t];
}

function evaluate(curve: Curve, t: number): Point {
	const weights = bernstein(t);
	return curve.reduce<Point>((sum, point, index) => add(sum, scale(point, weights[index])), {
		x: 0,
		y: 0
	});
}

function dropCloseSamples(samples: readonly Point[], minDistance: number): Point[] {
	const kept = samples.slice(0, 1);
	for (const sample of samples.slice(1)) {
		if (distanceBetween(sample, kept[kept.length - 1]) >= minDistance) kept.push(sample);
	}
	const last = samples[samples.length - 1];
	if (kept.length > 1) kept[kept.length - 1] = last;
	else if (distanceBetween(last, kept[0]) > 0) kept.push(last);
	return kept;
}

function findTangent(points: readonly Point[], from: number, limit: number, reach: number): Point {
	const step = Math.sign(limit - from);
	let index = from + step;
	while (index !== limit && distanceBetween(points[from], points[index]) < reach) index += step;
	return normalize(subtract(points[index], points[from]));
}

function measureLengths(points: readonly Point[], { first, last }: Run): number[] {
	const lengths = [0];
	for (let index = first + 1; index <= last; index += 1) {
		lengths.push(lengths[lengths.length - 1] + distanceBetween(points[index], points[index - 1]));
	}
	return lengths;
}

function distanceToLine(point: Point, start: Point, end: Point): number {
	const direction = subtract(end, start);
	const squaredLength = dot(direction, direction);
	if (squaredLength === 0) return distanceBetween(point, start);
	const t = Math.min(Math.max(dot(subtract(point, start), direction) / squaredLength, 0), 1);
	return distanceBetween(point, add(start, scale(direction, t)));
}

function fitCurve(
	points: readonly Point[],
	run: Run,
	parameters: readonly number[],
	maxHandleLength: number
): Curve {
	const start = points[run.first];
	const end = points[run.last];
	let c00 = 0;
	let c01 = 0;
	let c11 = 0;
	let x0 = 0;
	let x1 = 0;
	parameters.forEach((t, offset) => {
		const [b0, b1, b2, b3] = bernstein(t);
		const a0 = scale(run.startTangent, b1);
		const a1 = scale(run.endTangent, b2);
		const base = add(scale(start, b0 + b1), scale(end, b2 + b3));
		const rest = subtract(points[run.first + offset], base);
		c00 += dot(a0, a0);
		c01 += dot(a0, a1);
		c11 += dot(a1, a1);
		x0 += dot(a0, rest);
		x1 += dot(a1, rest);
	});
	const determinant = c00 * c11 - c01 * c01;
	const chord = distanceBetween(start, end);
	const fallback = chord * CHORD_HANDLE_RATIO;
	let startLength = determinant === 0 ? 0 : (x0 * c11 - x1 * c01) / determinant;
	let endLength = determinant === 0 ? 0 : (c00 * x1 - c01 * x0) / determinant;
	const minimum = chord * MIN_HANDLE_RATIO;
	const usable = (length: number) => length > minimum && length <= maxHandleLength;
	if (!usable(startLength) || !usable(endLength)) {
		startLength = fallback;
		endLength = fallback;
	}
	return [
		start,
		add(start, scale(run.startTangent, startLength)),
		add(end, scale(run.endTangent, endLength)),
		end
	];
}

function improveParameter(curve: Curve, point: Point, t: number): number {
	const [p0, p1, p2, p3] = curve;
	const u = 1 - t;
	const offset = subtract(evaluate(curve, t), point);
	const first = add(
		add(scale(subtract(p1, p0), 3 * u * u), scale(subtract(p2, p1), 6 * u * t)),
		scale(subtract(p3, p2), 3 * t * t)
	);
	const second = add(
		scale(add(subtract(p2, scale(p1, 2)), p0), 6 * u),
		scale(add(subtract(p3, scale(p2, 2)), p1), 6 * t)
	);
	const denominator = dot(first, first) + dot(offset, second);
	if (denominator === 0) return t;
	return Math.min(Math.max(t - dot(offset, first) / denominator, 0), 1);
}

function measureSampleError(
	points: readonly Point[],
	run: Run,
	curve: Curve,
	parameters: readonly number[]
): { error: number; index: number } {
	let error = 0;
	let index = Math.floor((run.first + run.last) / 2);
	for (let offset = 1; offset < parameters.length - 1; offset += 1) {
		const distance = distanceBetween(
			evaluate(curve, parameters[offset]),
			points[run.first + offset]
		);
		if (distance > error) {
			error = distance;
			index = run.first + offset;
		}
	}
	return { error, index };
}

function measureGapError(
	points: readonly Point[],
	run: Run,
	curve: Curve,
	parameters: readonly number[]
): number {
	let error = 0;
	for (let offset = 1; offset < parameters.length; offset += 1) {
		const start = points[run.first + offset - 1];
		const end = points[run.first + offset];
		const from = parameters[offset - 1];
		const step = (parameters[offset] - from) / GAP_SAMPLES;
		const bulge = distanceBetween(start, end) * GAP_BULGE_RATIO;
		for (let sample = 1; sample < GAP_SAMPLES; sample += 1) {
			const point = evaluate(curve, from + step * sample);
			error = Math.max(error, distanceToLine(point, start, end) - bulge);
		}
	}
	return error;
}

function fitRun(points: readonly Point[], run: Run, tolerance: number): Curve | number {
	const lengths = measureLengths(points, run);
	const total = lengths[lengths.length - 1];
	let parameters = lengths.map((length) => length / total);
	let curve = fitCurve(points, run, parameters, total);
	if (run.last - run.first === 1) return curve;
	let { error, index } = measureSampleError(points, run, curve, parameters);
	for (let pass = 0; pass < REPARAMETERIZATIONS && error > tolerance; pass += 1) {
		if (error > tolerance * REPARAMETERIZE_ERROR_FACTOR) break;
		const current = curve;
		parameters = parameters.map((t, offset) =>
			improveParameter(current, points[run.first + offset], t)
		);
		curve = fitCurve(points, run, parameters, total);
		({ error, index } = measureSampleError(points, run, curve, parameters));
	}
	if (error > tolerance) return index;
	return measureGapError(points, run, curve, parameters) <= tolerance ? curve : index;
}

function fitCurves(points: readonly Point[], tolerance: number): Curve[] {
	const reach = tolerance * TANGENT_REACH;
	const last = points.length - 1;
	const pending: Run[] = [
		{
			first: 0,
			last,
			startTangent: findTangent(points, 0, last, reach),
			endTangent: findTangent(points, last, 0, reach)
		}
	];
	const curves: Curve[] = [];
	for (let run = pending.pop(); run; run = pending.pop()) {
		const result = fitRun(points, run, tolerance);
		if (typeof result !== 'number') {
			curves.push(result);
			continue;
		}
		const before = findTangent(points, result, run.first, reach);
		const after = findTangent(points, result, run.last, reach);
		const along = normalize(subtract(before, after));
		const tangent = along.x === 0 && along.y === 0 ? before : along;
		pending.push(
			{ ...run, first: result, startTangent: scale(tangent, -1) },
			{ ...run, last: result, endTangent: tangent }
		);
	}
	return curves;
}

function joinCurves(curves: readonly Curve[]): PathPoint[] {
	const points: PathPoint[] = [{ ...curves[0][0] }];
	for (const [start, first, second, end] of curves) {
		points[points.length - 1].out = { ...subtract(first, start) };
		points.push({ ...end, in: { ...subtract(second, end) } });
	}
	return points;
}

export function fitFreehandPath(samples: readonly Point[], tolerance: number): PathPoint[] {
	if (samples.length === 0) return [];
	const points = dropCloseSamples(samples, tolerance / 2);
	if (points.length === 1) return [{ ...points[0] }, { ...points[0] }];
	if (points.length === 2) return points.map((point) => ({ ...point }));
	for (let current = tolerance; ; current *= 2) {
		const path = joinCurves(fitCurves(points, current));
		if (path.length <= MAX_PATH_POINTS) return path;
	}
}
