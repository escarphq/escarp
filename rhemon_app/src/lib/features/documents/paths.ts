// SPDX-License-Identifier: AGPL-3.0-only

import { resolveColor } from './colors.ts';
import type { ArticleDocument, DocumentNode, PathPoint, Stroke } from './types.ts';

export const MIN_PATH_POINTS = 2;
export const MAX_PATH_POINTS = 2000;
export const MAX_DOCUMENT_PATH_POINTS = 50_000;
export const MAX_STROKE_WIDTH = 1000;

const MAX_COORDINATE = 100_000;
const MAX_PATH_SIZE = 100_000;

export interface ResolvedPath {
	width: number;
	height: number;
	points: readonly PathPoint[];
	closed: boolean;
	fill: string | undefined;
	stroke: Stroke | undefined;
}

function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === 'object' && value !== null;
}

function isCoordinate(value: unknown): value is number {
	return typeof value === 'number' && Math.abs(value) <= MAX_COORDINATE;
}

function isPosition(value: unknown): boolean {
	return isRecord(value) && isCoordinate(value.x) && isCoordinate(value.y);
}

function isPathPoint(value: unknown): value is PathPoint {
	return (
		isRecord(value) &&
		isPosition(value) &&
		(value.in === undefined || isPosition(value.in)) &&
		(value.out === undefined || isPosition(value.out))
	);
}

function isPathSize(value: unknown): value is number {
	return typeof value === 'number' && value > 0 && value <= MAX_PATH_SIZE;
}

export function resolveStroke(stroke: unknown): Stroke | undefined {
	if (!isRecord(stroke)) return undefined;
	const color = resolveColor(stroke.color);
	const { width } = stroke;
	if (color === undefined || typeof width !== 'number') return undefined;
	return width > 0 && width <= MAX_STROKE_WIDTH ? { color, width } : undefined;
}

export function resolvePath(node: DocumentNode): ResolvedPath | undefined {
	const { width, height, points } = node;
	if (!isPathSize(width) || !isPathSize(height) || !Array.isArray(points)) return undefined;
	if (points.length < MIN_PATH_POINTS || points.length > MAX_PATH_POINTS) return undefined;
	if (!points.every(isPathPoint)) return undefined;
	const closed = node.closed === true;
	return {
		width,
		height,
		points,
		closed,
		fill: closed ? resolveColor(node.fill) : undefined,
		stroke: resolveStroke(node.stroke)
	};
}

export function countPathPoints(document: ArticleDocument): number {
	let count = 0;
	for (const node of Object.values(document.nodes)) {
		if (node.type === 'path' && Array.isArray(node.points)) count += node.points.length;
	}
	return count;
}

function formatSegment(start: PathPoint, end: PathPoint): string {
	if (!start.out && !end.in) return `L${end.x} ${end.y}`;
	const first = { x: start.x + (start.out?.x ?? 0), y: start.y + (start.out?.y ?? 0) };
	const second = { x: end.x + (end.in?.x ?? 0), y: end.y + (end.in?.y ?? 0) };
	return `C${first.x} ${first.y} ${second.x} ${second.y} ${end.x} ${end.y}`;
}

export function formatPathData(points: readonly PathPoint[], closed: boolean): string {
	const [first] = points;
	if (!first) return '';
	const segments = points.slice(1).map((point, index) => formatSegment(points[index], point));
	if (closed) segments.push(`${formatSegment(points[points.length - 1], first)}Z`);
	return `M${first.x} ${first.y}${segments.join('')}`;
}
