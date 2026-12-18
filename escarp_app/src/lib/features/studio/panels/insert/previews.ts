// SPDX-License-Identifier: AGPL-3.0-only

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

export const PREVIEW_WIDTH = 96;
export const PREVIEW_HEIGHT = 56;

const BAR_HEIGHT = 3;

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

function waveform(heights: readonly number[]): PreviewMark[] {
	const center = 28;
	const left = 21;
	const step = 5;
	const width = 2;
	return heights.map((height, index) =>
		box(left + index * step, center - height / 2, width, height, 'ink', { radius: width / 2 })
	);
}

function chartBars(): PreviewMark[] {
	const heights = [12, 22, 16, 28, 20];
	const baseline = 44;
	const left = 23;
	const step = 11;
	const width = 7;
	return heights.map((height, index) =>
		box(left + index * step, baseline - height, width, height, 'ink')
	);
}

const BLOCK_PREVIEWS: Readonly<Record<string, readonly PreviewMark[]>> = {
	image: [
		box(18, 8, 60, 40, 'shade', { radius: 2 }),
		dot(64, 18, 4, 'ink'),
		path('M18 44 L36 26 L48 38 L56 31 L78 46 L78 48 L18 48 Z', 'ink')
	],
	video: [
		box(18, 8, 60, 40, 'shade', { radius: 2 }),
		path('M43 19 L55 26 L43 33 Z', 'ink-strong'),
		line(24, 42, 72, 42),
		line(24, 42, 42, 42, 'line-strong'),
		dot(42, 42, 2, 'ink-strong')
	],
	audio: waveform([4, 10, 18, 8, 24, 14, 6, 20, 26, 12, 16, 6, 10, 4]),
	facts: [
		box(22, 6, 52, 44, 'line', { radius: 2 }),
		bar(28, 12, 22, 'ink-strong'),
		bar(28, 22, 12),
		bar(44, 22, 24),
		line(28, 29, 68, 29),
		bar(28, 33, 12),
		bar(44, 33, 18),
		line(28, 40, 68, 40),
		bar(28, 44, 12),
		bar(44, 44, 22)
	],
	table: [
		box(16, 8, 64, 10, 'shade', { radius: 0 }),
		box(16, 8, 64, 40, 'line', { radius: 2 }),
		line(16, 18, 80, 18),
		line(16, 28, 80, 28),
		line(16, 38, 80, 38),
		line(37, 8, 37, 48),
		line(59, 8, 59, 48)
	],
	chart: [...chartBars(), line(18, 44, 78, 44, 'line-strong'), line(18, 10, 18, 44)],
	map: [
		box(16, 8, 64, 40, 'line', { radius: 2 }),
		path(
			'M24 30 C24 20 34 15 42 18 C49 20 54 14 63 16 C72 18 74 28 69 35 C64 42 53 39 46 42 C37 46 24 40 24 30 Z',
			'shade'
		),
		path('M42 18 C45 26 52 28 58 34', 'line'),
		dot(56, 27, 3, 'ink-strong')
	],
	timeline: [
		line(14, 30, 82, 30, 'line-strong'),
		dot(22, 30, 3, 'ink-strong'),
		dot(41, 30, 3, 'ink'),
		dot(60, 30, 3, 'ink'),
		dot(76, 30, 3, 'ink-strong'),
		bar(16, 18, 12),
		bar(35, 38, 14),
		bar(54, 18, 12),
		bar(68, 38, 14)
	],
	formula: [
		path('M20 16 H32 M20 16 L27 28 L20 40 H32', 'line-strong'),
		line(38, 25, 46, 25, 'line-strong'),
		line(38, 31, 46, 31, 'line-strong'),
		bar(58, 17, 16, 'ink'),
		line(52, 28, 80, 28, 'line-strong'),
		bar(55, 36, 22, 'ink')
	],
	code: [
		box(16, 8, 64, 40, 'shade', { radius: 2 }),
		bar(22, 15, 18, 'ink-strong'),
		bar(28, 22, 30),
		bar(28, 29, 22),
		bar(34, 36, 16),
		bar(22, 42, 8, 'ink-strong')
	],
	group: [
		box(16, 8, 64, 40, 'line', { radius: 2, dashed: true }),
		box(23, 14, 28, 20, 'shade', { radius: 2 }),
		dot(60, 32, 10, 'shade'),
		bar(23, 39, 20)
	],
	columns: [
		box(16, 10, 30, 36, 'shade', { radius: 2 }),
		box(50, 10, 30, 36, 'shade', { radius: 2 }),
		bar(21, 16, 16, 'ink-strong'),
		bar(21, 23, 20),
		bar(21, 29, 14),
		bar(55, 16, 16, 'ink-strong'),
		bar(55, 23, 20),
		bar(55, 29, 14)
	],
	container: [
		box(16, 8, 64, 40, 'shade', { radius: 3 }),
		box(23, 14, 50, 28, 'line', { radius: 1, dashed: true }),
		bar(28, 20, 22, 'ink-strong'),
		bar(28, 27, 36),
		bar(28, 34, 28)
	],
	components: [
		box(22, 8, 52, 40, 'line', { radius: 2 }),
		box(22, 8, 52, 16, 'shade', { radius: 2 }),
		path('M30 12 L34 16 L30 20 L26 16 Z', 'ink-strong'),
		bar(28, 30, 26, 'ink-strong'),
		bar(28, 37, 36)
	],
	widgets: [
		box(18, 8, 60, 40, 'line', { radius: 2 }),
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
