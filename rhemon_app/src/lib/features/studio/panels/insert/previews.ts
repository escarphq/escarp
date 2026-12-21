// SPDX-License-Identifier: AGPL-3.0-only

import { SHAPE_KINDS, SHAPE_POINTS } from '#lib/features/documents/shapes.ts';
import type { ShapeKind } from '#lib/features/documents/types.ts';

export type PreviewTone = 'shade' | 'ink' | 'ink-strong' | 'line' | 'line-strong';

interface MarkStyle {
	tone: PreviewTone;
	dashed?: boolean;
}

export type PreviewMark =
	| (MarkStyle & {
			kind: 'rect';
			x: number;
			y: number;
			width: number;
			height: number;
			radius?: number;
	  })
	| (MarkStyle & { kind: 'circle'; x: number; y: number; radius: number })
	| (MarkStyle & { kind: 'line'; x1: number; y1: number; x2: number; y2: number })
	| (MarkStyle & { kind: 'path'; d: string });

export const PREVIEW_VIEW_BOX = { x: 10, y: 4, width: 76, height: 48 } as const;

const FRAME = { left: 16, top: 8, width: 64, height: 40 } as const;
const FRAME_RIGHT = FRAME.left + FRAME.width;
const FRAME_BOTTOM = FRAME.top + FRAME.height;
const CENTER_X = PREVIEW_VIEW_BOX.x + PREVIEW_VIEW_BOX.width / 2;
const CENTER_Y = PREVIEW_VIEW_BOX.y + PREVIEW_VIEW_BOX.height / 2;
const FRAME_RADIUS = 2;
const BAR_HEIGHT = 3;
const LINE_GAP = 7;
const SHAPE_SIZE = 32;

function box(
	x: number,
	y: number,
	width: number,
	height: number,
	tone: PreviewTone,
	options: { radius?: number; dashed?: boolean } = {}
): PreviewMark {
	return { kind: 'rect', x, y, width, height, tone, radius: options.radius ?? 1, ...options };
}

function frame(tone: PreviewTone, options: { dashed?: boolean } = {}): PreviewMark {
	return box(FRAME.left, FRAME.top, FRAME.width, FRAME.height, tone, {
		radius: FRAME_RADIUS,
		...options
	});
}

function bar(x: number, y: number, width: number, tone: PreviewTone = 'ink'): PreviewMark {
	return box(x, y, width, BAR_HEIGHT, tone, { radius: BAR_HEIGHT / 2 });
}

function dot(x: number, y: number, radius: number, tone: PreviewTone): PreviewMark {
	return { kind: 'circle', x, y, radius, tone };
}

function line(
	x1: number,
	y1: number,
	x2: number,
	y2: number,
	tone: PreviewTone = 'line',
	dashed = false
): PreviewMark {
	return { kind: 'line', x1, y1, x2, y2, tone, dashed };
}

function path(d: string, tone: PreviewTone): PreviewMark {
	return { kind: 'path', d, tone };
}

function centeredRow(count: number, width: number, gap: number): number[] {
	const total = count * width + (count - 1) * gap;
	const left = CENTER_X - total / 2;
	return Array.from({ length: count }, (_, index) => left + index * (width + gap));
}

function waveform(): PreviewMark[] {
	const heights = [6, 10, 16, 12, 22, 30, 24, 30, 22, 12, 16, 10, 6];
	const width = 2;
	const gap = 2.5;
	return centeredRow(heights.length, width, gap).map((x, index) =>
		box(x, CENTER_Y - heights[index] / 2, width, heights[index], 'ink-strong', {
			radius: width / 2
		})
	);
}

function chart(): PreviewMark[] {
	const heights = [12, 22, 16, 28, 20];
	const baseline = FRAME_BOTTOM - 4;
	const axisLeft = FRAME.left + 2;
	const axisRight = FRAME_RIGHT - 2;
	return [
		...centeredRow(heights.length, 7, 4).map((x, index) =>
			box(x, baseline - heights[index], 7, heights[index], 'ink', { radius: 1 })
		),
		line(axisLeft, baseline, axisRight, baseline, 'line-strong'),
		line(axisLeft, FRAME.top + 2, axisLeft, baseline)
	];
}

function timeline(): PreviewMark[] {
	const dots = centeredRow(4, 0, 17);
	const labelWidth = 14;
	return [
		line(FRAME.left, CENTER_Y, FRAME_RIGHT, CENTER_Y, 'line-strong'),
		...dots.flatMap((x, index) => [
			dot(x, CENTER_Y, 3, index === 0 ? 'ink-strong' : 'ink'),
			bar(
				x - labelWidth / 2,
				index % 2 === 0 ? CENTER_Y - 11 : CENTER_Y + 8,
				labelWidth,
				index === 0 ? 'ink-strong' : 'ink'
			)
		])
	];
}

function textLines(left: number, top: number, widths: readonly number[]): PreviewMark[] {
	return widths.map((width, index) =>
		bar(left, top + index * LINE_GAP, width, index === 0 ? 'ink-strong' : 'ink')
	);
}

function shape(kind: ShapeKind): PreviewMark {
	const left = CENTER_X - SHAPE_SIZE / 2;
	const top = CENTER_Y - SHAPE_SIZE / 2;
	if (kind === 'rectangle') return box(left, top, SHAPE_SIZE, SHAPE_SIZE, 'ink', { radius: 0 });
	if (kind === 'ellipse') return dot(CENTER_X, CENTER_Y, SHAPE_SIZE / 2, 'ink');
	const corners = SHAPE_POINTS[kind].map(
		([x, y]) => `${left + x * SHAPE_SIZE} ${top + y * SHAPE_SIZE}`
	);
	return path(`M${corners.join(' L')} Z`, 'ink');
}

const BLOCK_PREVIEWS: Readonly<Record<string, readonly PreviewMark[]>> = {
	...Object.fromEntries(SHAPE_KINDS.map((kind) => [kind, [shape(kind)]])),
	line: [line(FRAME.left, CENTER_Y, FRAME_RIGHT, CENTER_Y, 'line-strong')],
	connector: [
		box(FRAME.left, FRAME.top, 22, 16, 'shade', { radius: 2 }),
		box(FRAME_RIGHT - 22, FRAME_BOTTOM - 16, 22, 16, 'shade', { radius: 2 }),
		path(
			`M${FRAME.left + 22} ${FRAME.top + 8} H${CENTER_X} V${FRAME_BOTTOM - 8} H${FRAME_RIGHT - 24}`,
			'line-strong'
		),
		path(
			`M${FRAME_RIGHT - 28} ${FRAME_BOTTOM - 11} L${FRAME_RIGHT - 24} ${FRAME_BOTTOM - 8} L${FRAME_RIGHT - 28} ${FRAME_BOTTOM - 5}`,
			'line-strong'
		)
	],
	image: [
		frame('shade'),
		dot(68, 18, 4, 'ink'),
		path('M16 46 L33 28 L44 39 L52 32 L80 46 L80 48 L16 48 Z', 'ink')
	],
	video: [
		frame('shade'),
		path('M44 19 L54 25.5 L44 32 Z', 'ink-strong'),
		line(22, 41, 74, 41),
		line(22, 41, 40, 41, 'line-strong'),
		dot(40, 41, 2, 'ink-strong')
	],
	audio: waveform(),
	facts: [
		box(22, FRAME.top, 52, FRAME.height, 'line', { radius: FRAME_RADIUS }),
		bar(28, 13, 22, 'ink-strong'),
		...[22, 31, 40].flatMap((y, index) => [
			bar(28, y, 12),
			bar(44, y, [24, 18, 22][index]),
			...(index < 2 ? [line(28, y + 6, 68, y + 6)] : [])
		])
	],
	table: [
		box(FRAME.left, FRAME.top, FRAME.width, 10, 'shade', { radius: 0 }),
		frame('line'),
		line(FRAME.left, 18, FRAME_RIGHT, 18),
		line(FRAME.left, 28, FRAME_RIGHT, 28),
		line(FRAME.left, 38, FRAME_RIGHT, 38),
		line(37, FRAME.top, 37, FRAME_BOTTOM),
		line(59, FRAME.top, 59, FRAME_BOTTOM)
	],
	chart: chart(),
	map: [
		frame('line'),
		path(
			'M24 30 C24 21 33 16 41 18 C48 20 54 14 63 16 C72 18 74 28 69 35 C64 42 53 39 46 42 C37 46 24 39 24 30 Z',
			'shade'
		),
		{ kind: 'circle', x: 54, y: 26, radius: 6, tone: 'line-strong' },
		dot(54, 26, 2.5, 'ink-strong')
	],
	timeline: timeline(),
	formula: [
		path('M31 18 H21 L27 28 L21 38 H31', 'line-strong'),
		line(37, 25, 45, 25, 'line-strong'),
		line(37, 31, 45, 31, 'line-strong'),
		bar(53, 20, 20),
		line(51, 28, 75, 28, 'line-strong'),
		bar(55, 33, 16)
	],
	code: [
		frame('shade'),
		...[13, 20, 27, 34, 41].map((y) => bar(21, y, 3, 'ink')),
		bar(28, 13, 20, 'ink-strong'),
		bar(34, 20, 28),
		bar(34, 27, 20),
		bar(40, 34, 14),
		bar(28, 41, 8, 'ink-strong')
	],
	group: [
		frame('line', { dashed: true }),
		box(25, 15, 26, 20, 'ink', { radius: 2 }),
		dot(59, 31, 10, 'shade')
	],
	columns: [
		box(FRAME.left, FRAME.top, 30, FRAME.height, 'shade', { radius: FRAME_RADIUS }),
		box(50, FRAME.top, 30, FRAME.height, 'shade', { radius: FRAME_RADIUS }),
		...textLines(21, 15, [16, 20, 14, 18]),
		...textLines(55, 15, [16, 20, 14, 18])
	],
	container: [
		frame('shade'),
		box(23, 14, 50, 28, 'line', { radius: 1, dashed: true }),
		...textLines(29, 20, [22, 38, 30])
	],
	components: [
		frame('line'),
		box(FRAME.left, FRAME.top, FRAME.width, 16, 'shade', { radius: FRAME_RADIUS }),
		path('M28 12 L32 16 L28 20 L24 16 Z', 'ink-strong'),
		bar(36, 14.5, 22, 'ink-strong'),
		bar(24, 30, 32),
		bar(24, 37, 44)
	],
	widgets: [
		frame('line'),
		bar(24, 15, 20, 'ink-strong'),
		line(24, 28, 72, 28),
		line(24, 28, 50, 28, 'line-strong'),
		dot(50, 28, 3, 'ink-strong'),
		box(24, 36, 14, 7, 'shade', { radius: 3.5 }),
		dot(34.5, 39.5, 2.5, 'ink-strong')
	]
};

export function findBlockPreview(id: string): readonly PreviewMark[] | undefined {
	return BLOCK_PREVIEWS[id];
}
