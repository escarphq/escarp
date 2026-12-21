// SPDX-License-Identifier: AGPL-3.0-only

import { SHAPE_POINTS } from './shapes.ts';
import type { ConnectorMarker, ConnectorRoute, ConnectorSide, ShapeKind } from './types.ts';

export interface ConnectorPoint {
	x: number;
	y: number;
}

export interface ConnectorArea {
	left: number;
	top: number;
	right: number;
	bottom: number;
}

export interface ConnectorBox {
	center: ConnectorPoint;
	width: number;
	height: number;
	rotation: number;
	shape?: ShapeKind;
}

export interface ConnectorAttachment {
	box: ConnectorBox;
	side?: ConnectorSide;
}

export interface ConnectorLine {
	route: ConnectorRoute | 'straight';
	width: number;
	start?: ConnectorMarker;
	end?: ConnectorMarker;
}

export interface MarkerDrawing {
	data: string;
	filled: boolean;
}

export interface ConnectorGeometry {
	line: string;
	markers: readonly MarkerDrawing[];
	points: readonly ConnectorPoint[];
	bounds: { x: number; y: number; width: number; height: number };
}

interface Exit {
	point: ConnectorPoint;
	direction: ConnectorPoint;
	area: ConnectorArea;
}

interface SidePair {
	from: ConnectorSide;
	to: ConnectorSide;
}

interface Tip {
	marker: ConnectorMarker | undefined;
	point: ConnectorPoint;
	heading: ConnectorPoint;
	size: number;
}

export const CONNECTOR_SIDES: readonly ConnectorSide[] = ['top', 'right', 'bottom', 'left'];

const DIRECTIONS: readonly ConnectorPoint[] = [
	{ x: 0, y: -1 },
	{ x: 1, y: 0 },
	{ x: 0, y: 1 },
	{ x: -1, y: 0 }
];

const QUARTER_TURN = Math.PI / 2;
const MIN_LENGTH = 1;
const ELBOW_MARGIN = 24;
const CORNER_RADIUS = 8;
const BEND_COST = 32;
const BLOCKED_COST = 1_000_000;
const MAX_CURVE_REACH = 240;
const CURVE_SAMPLES = 24;
const MARKER_BASE_SIZE = 6;
const MARKER_SIZE_PER_WIDTH = 3;
const MARKER_HALF_WIDTH = 0.45;
const DIAMOND_HALF_WIDTH = 0.35;
const CIRCLE_RADIUS = 0.4;
const MAX_TRIM = 0.9;
const ARROW_VERTEX_INSET = Math.hypot(1, MARKER_HALF_WIDTH) / MARKER_HALF_WIDTH / 2;

function add(point: ConnectorPoint, vector: ConnectorPoint, factor = 1): ConnectorPoint {
	return { x: point.x + vector.x * factor, y: point.y + vector.y * factor };
}

function subtract(a: ConnectorPoint, b: ConnectorPoint): ConnectorPoint {
	return { x: a.x - b.x, y: a.y - b.y };
}

function dot(a: ConnectorPoint, b: ConnectorPoint): number {
	return a.x * b.x + a.y * b.y;
}

function rotate({ x, y }: ConnectorPoint, radians: number): ConnectorPoint {
	const cos = Math.cos(radians);
	const sin = Math.sin(radians);
	return { x: x * cos - y * sin, y: x * sin + y * cos };
}

function distance(a: ConnectorPoint, b: ConnectorPoint): number {
	return Math.hypot(b.x - a.x, b.y - a.y);
}

function directionBetween(from: ConnectorPoint, to: ConnectorPoint): ConnectorPoint {
	const length = distance(from, to);
	return length === 0
		? { x: 0, y: 0 }
		: { x: (to.x - from.x) / length, y: (to.y - from.y) / length };
}

function measureLength(points: readonly ConnectorPoint[]): number {
	return points
		.slice(1)
		.reduce((length, point, index) => length + distance(points[index], point), 0);
}

function toLocal(box: ConnectorBox, point: ConnectorPoint): ConnectorPoint {
	return rotate(subtract(point, box.center), -box.rotation);
}

function toWorld(box: ConnectorBox, local: ConnectorPoint): ConnectorPoint {
	return add(box.center, rotate(local, box.rotation));
}

function listCorners({ width, height }: ConnectorBox): ConnectorPoint[] {
	return [
		{ x: -width / 2, y: -height / 2 },
		{ x: width / 2, y: -height / 2 },
		{ x: width / 2, y: height / 2 },
		{ x: -width / 2, y: height / 2 }
	];
}

function listOutline(box: ConnectorBox): ConnectorPoint[] {
	const { shape, width, height } = box;
	if (shape === undefined || shape === 'rectangle' || shape === 'ellipse') return listCorners(box);
	return SHAPE_POINTS[shape].map(([x, y]) => ({ x: (x - 0.5) * width, y: (y - 0.5) * height }));
}

function crossEllipse(
	box: ConnectorBox,
	start: ConnectorPoint,
	path: ConnectorPoint
): number | undefined {
	const scale = { x: 2 / box.width, y: 2 / box.height };
	const from = { x: start.x * scale.x, y: start.y * scale.y };
	const along = { x: path.x * scale.x, y: path.y * scale.y };
	const a = dot(along, along);
	const b = dot(from, along);
	const discriminant = b * b - a * (dot(from, from) - 1);
	if (!(a > 0) || discriminant < 0) return undefined;
	const root = Math.sqrt(discriminant);
	return [(-b - root) / a, (-b + root) / a].find(isWithinSegment);
}

function crossEdge(
	start: ConnectorPoint,
	path: ConnectorPoint,
	a: ConnectorPoint,
	b: ConnectorPoint
): number | undefined {
	const edge = subtract(b, a);
	const denominator = path.x * edge.y - path.y * edge.x;
	if (denominator === 0) return undefined;
	const offset = subtract(a, start);
	const along = (offset.x * edge.y - offset.y * edge.x) / denominator;
	const across = (offset.x * path.y - offset.y * path.x) / denominator;
	return isWithinSegment(along) && isWithinSegment(across) ? along : undefined;
}

function isWithinSegment(position: number): boolean {
	return position >= 0 && position <= 1;
}

function findEntry(
	box: ConnectorBox,
	from: ConnectorPoint,
	to: ConnectorPoint
): ConnectorPoint | undefined {
	const start = toLocal(box, from);
	const path = subtract(toLocal(box, to), start);
	if (box.shape === 'ellipse') {
		const position = crossEllipse(box, start, path);
		return position === undefined ? undefined : add(from, subtract(to, from), position);
	}
	const outline = listOutline(box);
	const positions = outline.flatMap((point, index) => {
		const position = crossEdge(start, path, point, outline[(index + 1) % outline.length]);
		return position === undefined ? [] : [position];
	});
	return positions.length === 0 ? undefined : add(from, subtract(to, from), Math.min(...positions));
}

export function findAnchor(box: ConnectorBox, side: ConnectorSide): ConnectorPoint {
	const direction = DIRECTIONS[CONNECTOR_SIDES.indexOf(side)];
	const middle = toWorld(box, {
		x: (direction.x * box.width) / 2,
		y: (direction.y * box.height) / 2
	});
	return findEntry(box, middle, box.center) ?? middle;
}

function countQuarterTurns({ rotation }: ConnectorBox): number {
	return ((Math.round(rotation / QUARTER_TURN) % 4) + 4) % 4;
}

function findFacing(box: ConnectorBox, side: ConnectorSide): number {
	return (CONNECTOR_SIDES.indexOf(side) + countQuarterTurns(box)) % 4;
}

function findSideFacing(box: ConnectorBox, facing: number): ConnectorSide {
	return CONNECTOR_SIDES[(facing - countQuarterTurns(box) + 4) % 4];
}

function measureArea(box: ConnectorBox): ConnectorArea {
	const cos = Math.abs(Math.cos(box.rotation));
	const sin = Math.abs(Math.sin(box.rotation));
	const horizontal = (box.width * cos + box.height * sin) / 2;
	const vertical = (box.width * sin + box.height * cos) / 2;
	return {
		left: box.center.x - horizontal,
		top: box.center.y - vertical,
		right: box.center.x + horizontal,
		bottom: box.center.y + vertical
	};
}

function crossesArea(a: ConnectorPoint, b: ConnectorPoint, area: ConnectorArea): boolean {
	let entry = 0;
	let exit = 1;
	const limits = [
		{ start: a.x, change: b.x - a.x, low: area.left, high: area.right },
		{ start: a.y, change: b.y - a.y, low: area.top, high: area.bottom }
	];
	for (const { start, change, low, high } of limits) {
		if (change === 0) {
			if (start <= low || start >= high) return false;
			continue;
		}
		const [near, far] = [(low - start) / change, (high - start) / change].sort((x, y) => x - y);
		entry = Math.max(entry, near);
		exit = Math.min(exit, far);
	}
	return entry < exit;
}

function measureGaps(a: ConnectorArea, b: ConnectorArea): ConnectorPoint {
	return {
		x: Math.max(b.left - a.right, a.left - b.right),
		y: Math.max(b.top - a.bottom, a.top - b.bottom)
	};
}

function createExit(box: ConnectorBox, side: ConnectorSide): Exit {
	return {
		point: findAnchor(box, side),
		direction: DIRECTIONS[findFacing(box, side)],
		area: measureArea(box)
	};
}

function leaveArea(exit: Exit, other: Exit, margin: number): ConnectorPoint {
	const { point, direction, area } = exit;
	const gaps = measureGaps(area, other.area);
	const horizontal = direction.x !== 0;
	const gap = horizontal ? gaps.x : gaps.y;
	const toOther = horizontal ? other.area.left - area.left : other.area.top - area.top;
	const faces = gap > 0 && toOther * (direction.x + direction.y) > 0;
	const reach = faces ? Math.min(margin, gap / 2) : margin;
	return horizontal
		? { x: (direction.x > 0 ? area.right : area.left) + direction.x * reach, y: point.y }
		: { x: point.x, y: (direction.y > 0 ? area.bottom : area.top) + direction.y * reach };
}

function listTurns(
	start: number,
	end: number,
	a: { low: number; high: number },
	b: { low: number; high: number },
	margin: number
): number[] {
	const between = a.high < b.low ? [(a.high + b.low) / 2] : [];
	const reversed = b.high < a.low ? [(b.high + a.low) / 2] : [];
	return [
		...between,
		...reversed,
		start,
		end,
		Math.min(a.low, b.low) - margin,
		Math.max(a.high, b.high) + margin
	];
}

function simplifyPoints(points: readonly ConnectorPoint[]): ConnectorPoint[] {
	const simplified: ConnectorPoint[] = [];
	for (const point of points) {
		const last = simplified.at(-1);
		if (last && last.x === point.x && last.y === point.y) continue;
		const previous = simplified.at(-2);
		const straight =
			last &&
			previous &&
			((previous.x === last.x && last.x === point.x) ||
				(previous.y === last.y && last.y === point.y));
		if (straight) simplified.pop();
		simplified.push(point);
	}
	return simplified;
}

function countObstacles(corners: readonly ConnectorPoint[], from: Exit, to: Exit): number {
	const inner = corners.slice(1, -1);
	const crossings = inner
		.slice(1)
		.flatMap((point, index) =>
			[from.area, to.area].filter((area) => crossesArea(inner[index], point, area))
		).length;
	const stubs =
		Number(crossesArea(corners[0], corners[1], to.area)) +
		Number(crossesArea(corners.at(-2)!, corners.at(-1)!, from.area));
	const reversals =
		Number(dot(directionBetween(corners[1], corners[2]), from.direction) < 0) +
		Number(dot(directionBetween(corners.at(-2)!, corners.at(-3)!), to.direction) < 0);
	return crossings + stubs + reversals;
}

function routeElbow(
	from: Exit,
	to: Exit,
	margin: number
): { points: ConnectorPoint[]; cost: number } {
	const start = leaveArea(from, to, margin);
	const end = leaveArea(to, from, margin);
	const xs = listTurns(
		start.x,
		end.x,
		{ low: from.area.left, high: from.area.right },
		{ low: to.area.left, high: to.area.right },
		margin
	);
	const ys = listTurns(
		start.y,
		end.y,
		{ low: from.area.top, high: from.area.bottom },
		{ low: to.area.top, high: to.area.bottom },
		margin
	);
	const middles = [
		...xs.map((x) => [
			{ x, y: start.y },
			{ x, y: end.y }
		]),
		...ys.map((y) => [
			{ x: start.x, y },
			{ x: end.x, y }
		])
	];
	let best: { points: ConnectorPoint[]; cost: number } = { points: [], cost: Infinity };
	for (const middle of middles) {
		const inner = simplifyPoints([start, ...middle, end]);
		const corners = [from.point, ...inner, to.point];
		const points = simplifyPoints(corners);
		const cost =
			measureLength(points) +
			(points.length - 2) * BEND_COST +
			(inner.length > 1 ? countObstacles(corners, from, to) * BLOCKED_COST : 0);
		if (cost < best.cost) best = { points, cost };
	}
	return best;
}

function listSidePairs(from: ConnectorAttachment, to: ConnectorAttachment): SidePair[] {
	const gaps = measureGaps(measureArea(from.box), measureArea(to.box));
	if (!from.side && !to.side && Math.max(gaps.x, gaps.y) > 0) {
		const offset = subtract(to.box.center, from.box.center);
		const facing = gaps.x >= gaps.y ? (offset.x > 0 ? 1 : 3) : offset.y > 0 ? 2 : 0;
		return [
			{
				from: findSideFacing(from.box, facing),
				to: findSideFacing(to.box, (facing + 2) % 4)
			}
		];
	}
	const fromSides = from.side ? [from.side] : CONNECTOR_SIDES;
	const toSides = to.side ? [to.side] : CONNECTOR_SIDES;
	return fromSides.flatMap((fromSide) => toSides.map((toSide) => ({ from: fromSide, to: toSide })));
}

function chooseElbow(from: ConnectorAttachment, to: ConnectorAttachment, margin: number) {
	let best: { sides: SidePair; points: ConnectorPoint[]; cost: number } | undefined;
	for (const sides of listSidePairs(from, to)) {
		const elbow = routeElbow(
			createExit(from.box, sides.from),
			createExit(to.box, sides.to),
			margin
		);
		if (!best || elbow.cost < best.cost) best = { sides, ...elbow };
	}
	return best!;
}

function aimStraight(
	from: ConnectorAttachment,
	to: ConnectorAttachment
): [ConnectorPoint, ConnectorPoint] | undefined {
	const origin = from.side ? findAnchor(from.box, from.side) : from.box.center;
	const target = to.side ? findAnchor(to.box, to.side) : to.box.center;
	const start = from.side || isPoint(from.box) ? origin : findEntry(from.box, target, origin);
	const end = to.side || isPoint(to.box) ? target : findEntry(to.box, origin, target);
	if (!start || !end) return undefined;
	return dot(subtract(end, start), subtract(target, origin)) > 0 ? [start, end] : undefined;
}

function isPoint(box: ConnectorBox): boolean {
	return box.width === 0 && box.height === 0;
}

function measureMarker(width: number): number {
	return MARKER_BASE_SIZE + MARKER_SIZE_PER_WIDTH * width;
}

function measureTrim({ marker, size }: Tip, width: number): number {
	switch (marker) {
		case undefined:
			return 0;
		case 'arrow':
			return width * ARROW_VERTEX_INSET;
		case 'triangle':
		case 'diamond':
			return size / 2;
		case 'circle':
			return size * CIRCLE_RADIUS;
		case 'bar':
			return width / 2;
	}
}

function format(value: number): string {
	return String(Math.round(value * 100) / 100 || 0);
}

function formatPoint({ x, y }: ConnectorPoint): string {
	return `${format(x)} ${format(y)}`;
}

function formatPolyline(points: readonly ConnectorPoint[]): string {
	return `M${points.map(formatPoint).join('L')}`;
}

function formatRounded(points: readonly ConnectorPoint[]): string {
	const corners = points.slice(1, -1).map((corner, index) => {
		const previous = points[index];
		const next = points[index + 2];
		const radius = Math.min(
			CORNER_RADIUS,
			distance(previous, corner) / 2,
			distance(corner, next) / 2
		);
		const before = add(corner, directionBetween(corner, previous), radius);
		const after = add(corner, directionBetween(corner, next), radius);
		return `L${formatPoint(before)}Q${formatPoint(corner)} ${formatPoint(after)}`;
	});
	return `M${formatPoint(points[0])}${corners.join('')}L${formatPoint(points.at(-1)!)}`;
}

function drawMarker({ marker, point, heading, size }: Tip, width: number): MarkerDrawing[] {
	const across = { x: -heading.y, y: heading.x };
	const at = (back: number, aside: number) => add(add(point, heading, -back), across, aside);
	const half = size * MARKER_HALF_WIDTH;
	switch (marker) {
		case undefined:
			return [];
		case 'arrow': {
			const inset = width * ARROW_VERTEX_INSET;
			const wings = [at(inset + size, half), at(inset, 0), at(inset + size, -half)];
			return [{ data: formatPolyline(wings), filled: false }];
		}
		case 'triangle':
			return [
				{ data: `${formatPolyline([point, at(size, half), at(size, -half)])}Z`, filled: true }
			];
		case 'diamond': {
			const aside = size * DIAMOND_HALF_WIDTH;
			const corners = [point, at(size / 2, aside), at(size, 0), at(size / 2, -aside)];
			return [{ data: `${formatPolyline(corners)}Z`, filled: true }];
		}
		case 'circle': {
			const radius = size * CIRCLE_RADIUS;
			const arc = `A${format(radius)} ${format(radius)} 0 1 1`;
			const back = at(2 * radius, 0);
			const data = `M${formatPoint(point)}${arc} ${formatPoint(back)}${arc} ${formatPoint(point)}Z`;
			return [{ data, filled: true }];
		}
		case 'bar':
			return [{ data: formatPolyline([at(width / 2, half), at(width / 2, -half)]), filled: false }];
	}
}

function sampleCurve(
	start: ConnectorPoint,
	first: ConnectorPoint,
	second: ConnectorPoint,
	end: ConnectorPoint
): ConnectorPoint[] {
	return Array.from({ length: CURVE_SAMPLES + 1 }, (_, index) => {
		const t = index / CURVE_SAMPLES;
		const u = 1 - t;
		const weights = [u * u * u, 3 * u * u * t, 3 * u * t * t, t * t * t];
		const controls = [start, first, second, end];
		return {
			x: controls.reduce((sum, control, order) => sum + control.x * weights[order], 0),
			y: controls.reduce((sum, control, order) => sum + control.y * weights[order], 0)
		};
	});
}

function createTips(points: readonly ConnectorPoint[], line: ConnectorLine): [Tip, Tip] {
	const start = points[0];
	const end = points.at(-1)!;
	const shared = points.length === 2 && line.start && line.end ? 2 : 1;
	const size = (length: number) => Math.min(measureMarker(line.width), length / shared);
	return [
		{
			marker: line.start,
			point: start,
			heading: directionBetween(points[1], start),
			size: size(distance(start, points[1]))
		},
		{
			marker: line.end,
			point: end,
			heading: directionBetween(points.at(-2)!, end),
			size: size(distance(points.at(-2)!, end))
		}
	];
}

function trimTips(points: readonly ConnectorPoint[], tips: [Tip, Tip], width: number) {
	const trimmed = [...points];
	const [start, end] = tips;
	const firstLength = distance(points[0], points[1]);
	const startTrim = Math.min(measureTrim(start, width), firstLength * MAX_TRIM);
	trimmed[0] = add(points[0], start.heading, -startTrim);
	const lastLength = distance(trimmed.at(-2)!, points.at(-1)!);
	const endTrim = Math.min(measureTrim(end, width), lastLength * MAX_TRIM);
	trimmed[trimmed.length - 1] = add(points.at(-1)!, end.heading, -endTrim);
	return trimmed;
}

function surround(points: readonly ConnectorPoint[], reach: number): ConnectorGeometry['bounds'] {
	const xs = points.map(({ x }) => x);
	const ys = points.map(({ y }) => y);
	const x = Math.floor(Math.min(...xs) - reach);
	const y = Math.floor(Math.min(...ys) - reach);
	return {
		x,
		y,
		width: Math.ceil(Math.max(...xs) + reach) - x,
		height: Math.ceil(Math.max(...ys) + reach) - y
	};
}

function finish(
	points: readonly ConnectorPoint[],
	tips: [Tip, Tip],
	line: ConnectorLine,
	data: string
): ConnectorGeometry {
	const largest = Math.max(...tips.map(({ marker, size }) => (marker ? size : 0)));
	return {
		line: data,
		markers: tips.flatMap((tip) => drawMarker(tip, line.width)),
		points,
		bounds: surround(points, largest * MARKER_HALF_WIDTH + line.width / 2)
	};
}

function drawSegments(points: readonly ConnectorPoint[], line: ConnectorLine): ConnectorGeometry {
	const tips = createTips(points, line);
	const trimmed = trimTips(points, tips, line.width);
	const data = line.route === 'elbow' ? formatRounded(trimmed) : formatPolyline(trimmed);
	return finish(points, tips, line, data);
}

function drawCurve(
	from: ConnectorAttachment,
	to: ConnectorAttachment,
	sides: SidePair,
	line: ConnectorLine
): ConnectorGeometry {
	const start = findAnchor(from.box, sides.from);
	const end = findAnchor(to.box, sides.to);
	const length = distance(start, end);
	const leave = rotate(DIRECTIONS[CONNECTOR_SIDES.indexOf(sides.from)], from.box.rotation);
	const arrive = rotate(DIRECTIONS[CONNECTOR_SIDES.indexOf(sides.to)], to.box.rotation);
	const size = Math.min(measureMarker(line.width), length / 2);
	const tips: [Tip, Tip] = [
		{ marker: line.start, point: start, heading: { x: -leave.x, y: -leave.y }, size },
		{ marker: line.end, point: end, heading: { x: -arrive.x, y: -arrive.y }, size }
	];
	const [first, last] = tips.map((tip) =>
		add(tip.point, tip.heading, -Math.min(measureTrim(tip, line.width), length / 2))
	);
	const reach = Math.min(length / 2, MAX_CURVE_REACH);
	const controls = [add(first, leave, reach), add(last, arrive, reach)] as const;
	const data = `M${formatPoint(first)}C${[...controls, last].map(formatPoint).join(' ')}`;
	return finish([start, ...sampleCurve(first, ...controls, last), end], tips, line, data);
}

export function routeConnector(
	from: ConnectorAttachment,
	to: ConnectorAttachment,
	line: ConnectorLine
): ConnectorGeometry | undefined {
	const straight = line.route === 'straight' ? aimStraight(from, to) : undefined;
	if (straight && measureLength(straight) >= MIN_LENGTH) return drawSegments(straight, line);
	const marked = line.start !== undefined || line.end !== undefined;
	const margin = Math.max(ELBOW_MARGIN, marked ? measureMarker(line.width) + CORNER_RADIUS : 0);
	const { sides, points } = chooseElbow(from, to, margin);
	if (line.route === 'elbow') {
		return measureLength(points) >= MIN_LENGTH ? drawSegments(points, line) : undefined;
	}
	const ends = [findAnchor(from.box, sides.from), findAnchor(to.box, sides.to)];
	if (measureLength(ends) < MIN_LENGTH) return undefined;
	return line.route === 'curve' ? drawCurve(from, to, sides, line) : drawSegments(ends, line);
}

export function measureConnectorDistance(
	{ points }: ConnectorGeometry,
	target: ConnectorPoint
): number {
	return points.slice(1).reduce((nearest, end, index) => {
		const start = points[index];
		const path = subtract(end, start);
		const squared = dot(path, path);
		const position = squared === 0 ? 0 : dot(subtract(target, start), path) / squared;
		const closest = add(start, path, Math.min(Math.max(position, 0), 1));
		return Math.min(nearest, distance(closest, target));
	}, Infinity);
}

export function connectorCrossesArea({ points }: ConnectorGeometry, area: ConnectorArea): boolean {
	return points.slice(1).some((end, index) => crossesArea(points[index], end, area));
}
