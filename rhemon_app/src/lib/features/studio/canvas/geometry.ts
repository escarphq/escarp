// SPDX-License-Identifier: AGPL-3.0-only

export interface Point {
	x: number;
	y: number;
}

export interface Rect {
	x: number;
	y: number;
	width: number;
	height: number;
}

export interface Box extends Rect {
	rotation: number;
}

const DEGREES_PER_RADIAN = 180 / Math.PI;
const FULL_TURN = 360;
const HALF_TURN = 180;

export function toRadians(degrees: number): number {
	return degrees / DEGREES_PER_RADIAN;
}

export function toDegrees(radians: number): number {
	return radians * DEGREES_PER_RADIAN;
}

export function rotatePoint(point: Point, degrees: number): Point {
	const radians = toRadians(degrees);
	const cos = Math.cos(radians);
	const sin = Math.sin(radians);
	return { x: point.x * cos - point.y * sin, y: point.x * sin + point.y * cos };
}

export function boxCenter(box: Rect): Point {
	return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
}

export function boxCorners(box: Box): Point[] {
	const center = boxCenter(box);
	const halfWidth = box.width / 2;
	const halfHeight = box.height / 2;
	return [
		{ x: -halfWidth, y: -halfHeight },
		{ x: halfWidth, y: -halfHeight },
		{ x: halfWidth, y: halfHeight },
		{ x: -halfWidth, y: halfHeight }
	].map((corner) => {
		const rotated = rotatePoint(corner, box.rotation);
		return { x: center.x + rotated.x, y: center.y + rotated.y };
	});
}

export function containsPoint(box: Box, point: Point): boolean {
	const center = boxCenter(box);
	const local = rotatePoint({ x: point.x - center.x, y: point.y - center.y }, -box.rotation);
	return Math.abs(local.x) <= box.width / 2 && Math.abs(local.y) <= box.height / 2;
}

export function rectFromPoints(points: readonly Point[]): Rect {
	const xs = points.map((point) => point.x);
	const ys = points.map((point) => point.y);
	const x = Math.min(...xs);
	const y = Math.min(...ys);
	return { x, y, width: Math.max(...xs) - x, height: Math.max(...ys) - y };
}

export function boundingRect(box: Box): Rect {
	return box.rotation === 0
		? { x: box.x, y: box.y, width: box.width, height: box.height }
		: rectFromPoints(boxCorners(box));
}

export function unionRects(rects: readonly Rect[]): Rect | undefined {
	if (rects.length === 0) return undefined;
	return rectFromPoints(
		rects.flatMap((rect) => [
			{ x: rect.x, y: rect.y },
			{ x: rect.x + rect.width, y: rect.y + rect.height }
		])
	);
}

export function rectsIntersect(a: Rect, b: Rect): boolean {
	return (
		a.x <= b.x + b.width && b.x <= a.x + a.width && a.y <= b.y + b.height && b.y <= a.y + a.height
	);
}

export function normalizeRotation(degrees: number): number {
	const turned = ((((degrees + HALF_TURN) % FULL_TURN) + FULL_TURN) % FULL_TURN) - HALF_TURN;
	return turned === -HALF_TURN ? HALF_TURN : turned;
}

export function snapRotation(degrees: number, step: number): number {
	return normalizeRotation(Math.round(degrees / step) * step);
}

export function measureAngle(center: Point, point: Point): number {
	return toDegrees(Math.atan2(point.y - center.y, point.x - center.x));
}

export function snapToGrid(value: number, size: number): number {
	return Math.round(value / size) * size;
}
