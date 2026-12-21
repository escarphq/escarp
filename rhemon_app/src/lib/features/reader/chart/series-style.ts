// SPDX-License-Identifier: AGPL-3.0-only

interface SeriesPaint {
	index: number;
	color: string | undefined;
}

export type PatternKind = 'rising' | 'falling';

const PALETTE_SIZE = 8;
const PATTERNS: readonly (PatternKind | undefined)[] = [undefined, 'rising', 'falling'];
const MARKERS: readonly string[] = [
	'M0-4A4 4 0 0 1 0 4A4 4 0 0 1 0-4Z',
	'M-3.6-3.6H3.6V3.6H-3.6Z',
	'M0-4.6L4.4 3.4H-4.4Z',
	'M0-5L5 0L0 5L-5 0Z',
	'M0 4.6L-4.4-3.4H4.4Z'
];

export function findPattern(index: number): PatternKind | undefined {
	return PATTERNS[index % PATTERNS.length];
}

export function findMarkerPath(index: number): string {
	return MARKERS[index % MARKERS.length];
}

export function findPaletteColor(index: number): string {
	return `var(--color-chart-${(index % PALETTE_SIZE) + 1})`;
}

function resolvePaint({ index, color }: SeriesPaint): string {
	if (color === undefined) return findPaletteColor(index);
	return `light-dark(oklch(from ${color} min(l, 0.8) c h / alpha), oklch(from ${color} max(l, 0.5) c h / alpha))`;
}

export function formatPaintProperties(colors: readonly (string | undefined)[]): string {
	return colors
		.map((color, index) => `--chart-paint-${index}: ${resolvePaint({ index, color })}`)
		.join('; ');
}

export function referPaint(index: number): string {
	return `var(--chart-paint-${index})`;
}

export function referFill(scope: string, index: number): string {
	return findPattern(index) ? `url(#${scope}-pattern-${index})` : referPaint(index);
}
