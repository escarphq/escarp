// SPDX-License-Identifier: AGPL-3.0-only

import { BREAKPOINTS, resolveLayout } from '#lib/features/documents/layout.ts';
import { setFrame, setNodeField, type Operation } from '#lib/features/documents/operations.ts';
import { resolvePath } from '#lib/features/documents/paths.ts';
import type {
	ArticleDocument,
	Breakpoint,
	DocumentNode,
	Frame,
	Frames,
	NodeId,
	PathNode,
	PathPoint,
	Stroke
} from '#lib/features/documents/types.ts';
import { transferTop } from '../canvas/document-end.ts';
import {
	boxCenter,
	containsPoint,
	rotatePoint,
	type Box,
	type Point,
	type Rect
} from '../canvas/geometry.ts';
import { findTopZ } from '../canvas/transforms.ts';
import {
	isInsidePath,
	locateOnPath,
	measurePathBounds,
	roundCoordinate,
	roundPathPoint,
	transformPathPoints
} from './path-geometry.ts';
import { DEFAULT_INK } from '../style/default-colors.ts';

export const DEFAULT_STROKE: Stroke = { color: DEFAULT_INK, width: 4 };
export const MIN_PATH_SIZE = 8;
const MIN_FRAME_SIZE = 0.01;

export interface PathStyle {
	stroke: Stroke | undefined;
	fill: string | undefined;
}

export interface PathPlacement {
	box: Box;
	width: number;
	height: number;
}

interface FittedPath {
	box: Rect;
	points: PathPoint[];
}

function fitAxis(start: number, size: number): { start: number; size: number } {
	const end = Math.ceil(start + size);
	const first = Math.floor(start);
	if (end - first >= MIN_PATH_SIZE) return { start: first, size: end - first };
	return { start: Math.floor(start + size / 2 - MIN_PATH_SIZE / 2), size: MIN_PATH_SIZE };
}

function fitPath(points: readonly PathPoint[], closed: boolean): FittedPath {
	const bounds = measurePathBounds(points, closed);
	const horizontal = fitAxis(bounds.x, bounds.width);
	const vertical = fitAxis(bounds.y, bounds.height);
	const box = {
		x: horizontal.start,
		y: vertical.start,
		width: horizontal.size,
		height: vertical.size
	};
	const moved = transformPathPoints(
		points,
		(point) => ({ x: point.x - box.x, y: point.y - box.y }),
		(vector) => vector
	);
	return { box, points: moved.map(roundPathPoint) };
}

export function createPathNode(
	document: ArticleDocument,
	containerId: NodeId,
	breakpoint: Breakpoint,
	points: readonly PathPoint[],
	closed: boolean,
	style: PathStyle
): PathNode {
	const fitted = fitPath(points, closed);
	const container = document.nodes[containerId];
	const layouts = BREAKPOINTS.flatMap((candidate) => {
		const layout = resolveLayout(container, candidate);
		return layout?.source === candidate ? [layout] : [];
	});
	const active = layouts.find((layout) => layout.source === breakpoint);
	const topIn = transferTop(document, containerId, active, fitted.box.y);
	const frames: Frames = {};
	for (const layout of layouts) {
		const ratio = active ? layout.width / active.width : 1;
		frames[layout.source] = {
			x: roundCoordinate(fitted.box.x * ratio),
			y: topIn(layout, roundCoordinate(fitted.box.y * ratio)),
			width: roundCoordinate(fitted.box.width * ratio),
			height: roundCoordinate(fitted.box.height * ratio),
			z: findTopZ(document, layout.source) + 1
		};
	}
	const node: PathNode = {
		type: 'path',
		width: fitted.box.width,
		height: fitted.box.height,
		points: fitted.points
	};
	if (closed) node.closed = true;
	if (closed && style.fill) node.fill = style.fill;
	if (style.stroke) node.stroke = { ...style.stroke };
	if (layouts.length > 0) node.frames = frames;
	return node;
}

function moveFrame(frame: Frame, node: PathNode, box: Rect): Frame {
	const scaleX = frame.width / node.width;
	const scaleY = frame.height / node.height;
	const width = Math.max(box.width * scaleX, MIN_FRAME_SIZE);
	const height = Math.max(box.height * scaleY, MIN_FRAME_SIZE);
	const offset = rotatePoint(
		{
			x: (box.x + box.width / 2) * scaleX - frame.width / 2,
			y: (box.y + box.height / 2) * scaleY - frame.height / 2
		},
		frame.rotation ?? 0
	);
	const center = boxCenter(frame);
	return {
		...frame,
		x: roundCoordinate(center.x + offset.x - width / 2),
		y: roundCoordinate(center.y + offset.y - height / 2),
		width: roundCoordinate(width),
		height: roundCoordinate(height)
	};
}

export function replacePathPoints(
	id: NodeId,
	node: PathNode,
	points: readonly PathPoint[],
	closed: boolean
): Operation[] {
	const fitted = fitPath(points, closed);
	const operations: Operation[] = [
		setNodeField(id, 'width', fitted.box.width),
		setNodeField(id, 'height', fitted.box.height),
		setNodeField(id, 'points', fitted.points)
	];
	if (closed !== (node.closed === true)) {
		operations.push(setNodeField(id, 'closed', closed ? true : undefined));
		if (!closed && node.fill !== undefined) operations.push(setNodeField(id, 'fill', undefined));
	}
	for (const breakpoint of BREAKPOINTS) {
		const frame = node.frames?.[breakpoint];
		if (frame) operations.push(setFrame(id, breakpoint, moveFrame(frame, node, fitted.box)));
	}
	return operations;
}

export function scalePathToFrame(id: NodeId, node: DocumentNode, frame: Frame): Operation[] {
	const path = node.type === 'path' ? resolvePath(node) : undefined;
	if (!path || (path.width === frame.width && path.height === frame.height)) return [];
	const ratio = { x: frame.width / path.width, y: frame.height / path.height };
	const scale = (point: Point) => ({ x: point.x * ratio.x, y: point.y * ratio.y });
	return [
		setNodeField(id, 'width', frame.width),
		setNodeField(id, 'height', frame.height),
		setNodeField(id, 'points', transformPathPoints(path.points, scale, scale).map(roundPathPoint))
	];
}

export function toPathPoint({ box, width, height }: PathPlacement, design: Point): Point {
	const center = boxCenter(box);
	const local = rotatePoint({ x: design.x - center.x, y: design.y - center.y }, -box.rotation);
	return {
		x: ((local.x + box.width / 2) * width) / box.width,
		y: ((local.y + box.height / 2) * height) / box.height
	};
}

export function toDesignPoint({ box, width, height }: PathPlacement, point: Point): Point {
	const center = boxCenter(box);
	const rotated = rotatePoint(
		{
			x: (point.x * box.width) / width - box.width / 2,
			y: (point.y * box.height) / height - box.height / 2
		},
		box.rotation
	);
	return { x: center.x + rotated.x, y: center.y + rotated.y };
}

export function toDesignPath(placement: PathPlacement, points: readonly PathPoint[]): PathPoint[] {
	const origin = toDesignPoint(placement, { x: 0, y: 0 });
	return transformPathPoints(
		points,
		(point) => toDesignPoint(placement, point),
		(vector) => {
			const end = toDesignPoint(placement, vector);
			return { x: end.x - origin.x, y: end.y - origin.y };
		}
	);
}

export function hitsPath(node: DocumentNode, box: Box, design: Point, tolerance: number): boolean {
	const path = resolvePath(node);
	if (!path) return false;
	const reach = tolerance + (path.stroke?.width ?? 0) / 2;
	const reachable = {
		...box,
		x: box.x - reach,
		y: box.y - reach,
		width: box.width + 2 * reach,
		height: box.height + 2 * reach
	};
	if (!containsPoint(reachable, design)) return false;
	const points = toDesignPath({ box, width: path.width, height: path.height }, path.points);
	const nearest = locateOnPath(points, path.closed, design);
	if (nearest && nearest.distance <= reach) return true;
	return path.fill !== undefined && isInsidePath(points, design);
}

export function toPathPoints(placement: PathPlacement, points: readonly PathPoint[]): PathPoint[] {
	const origin = toPathPoint(placement, { x: 0, y: 0 });
	return transformPathPoints(
		points,
		(point) => toPathPoint(placement, point),
		(vector) => {
			const end = toPathPoint(placement, vector);
			return { x: end.x - origin.x, y: end.y - origin.y };
		}
	);
}
