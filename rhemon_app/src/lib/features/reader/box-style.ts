// SPDX-License-Identifier: AGPL-3.0-only

import {
	findSurfaceColor,
	resolveBackgroundTone,
	type Tone
} from '#lib/features/documents/color-contrast.ts';
import {
	resolveNodeStyle,
	type ResolvedBackground,
	type ResolvedBorder,
	type ResolvedGradient,
	type ResolvedShadow,
	type ResolvedStyle,
	type ResolvedTypography
} from '#lib/features/documents/node-style.ts';
import { isShapeKind, SHAPE_POINTS } from '#lib/features/documents/shapes.ts';
import type {
	DocumentNode,
	FontFamily,
	KnownNodeType,
	ShapeKind
} from '#lib/features/documents/types.ts';
import type { MediaSource, ResolvedMedia } from './media.ts';

export interface Box {
	classes: readonly string[];
	style: string;
	tone: Tone | undefined;
	paint: ResolvedBackground | undefined;
}

type Properties = Record<string, number | string | undefined>;

const FONT_FAMILIES: Readonly<Record<FontFamily, string>> = {
	sans: 'var(--font-family-sans)',
	reading: 'var(--font-family-reading)',
	serif: 'var(--font-family-serif)',
	mono: 'var(--font-family-mono)'
};

const FRAME_BOX_TYPES: ReadonlySet<string> = new Set<KnownNodeType>([
	'article',
	'profile',
	'group',
	'heading',
	'text',
	'facts',
	'table',
	'chart',
	'formula'
]);

const DEFAULT_RADII: Readonly<Partial<Record<string, string>>> = { facts: 'var(--radius-md)' };

const PLAIN_BOX: Box = { classes: [], style: '', tone: undefined, paint: undefined };

const PERCENT = 100;
const RETINA_DENSITY = 2;
const UNSAFE_URL_CHARACTERS = /["\\\p{Cc}]/gu;
const HEX_RADIX = 16;

function toPercent(share: number): string {
	return `${Number((share * PERCENT).toFixed(4))}%`;
}

function toDesignLength(value: number): string {
	return `calc(${value} * var(--canvas-unit, 1px))`;
}

export function declareProperties(properties: Properties): string {
	return Object.entries(properties)
		.filter(([, value]) => value !== undefined)
		.map(([name, value]) => `${name}: ${value}`)
		.join('; ');
}

export function formatGradient(gradient: ResolvedGradient): string {
	const stops = gradient.stops.map(({ color, position }) => `${color} ${toPercent(position)}`);
	const shape =
		gradient.type === 'linear'
			? `${gradient.angle}deg`
			: `circle calc(${gradient.radius} * 100cqmax) at ${toPercent(gradient.x)} ${toPercent(gradient.y)}`;
	return `${gradient.type}-gradient(${[shape, ...stops].join(', ')})`;
}

function formatBoxShadow(shadows: readonly ResolvedShadow[]): string {
	return shadows
		.map(({ x, y, blur, spread, color }) =>
			[...[x, y, blur, spread].map(toDesignLength), color].join(' ')
		)
		.join(', ');
}

function formatOutlineShadow(shadows: readonly ResolvedShadow[]): string {
	return shadows
		.map(({ x, y, blur, color }) => {
			const lengths = [x, y, blur / 2].map(toDesignLength).join(' ');
			return `drop-shadow(${lengths} ${color})`;
		})
		.join(' ');
}

function listTypographyProperties(typography: ResolvedTypography | undefined): Properties {
	if (!typography) return {};
	return {
		'--node-font': typography.font && FONT_FAMILIES[typography.font],
		'--node-size': typography.size,
		'--node-weight': typography.weight,
		'--node-line-height': typography.lineHeight,
		'--node-letter-spacing': typography.letterSpacing,
		'--node-align': typography.align,
		'--node-paragraph-spacing': typography.paragraphSpacing,
		'--node-text-color': typography.color
	};
}

function listBorderProperties(border: ResolvedBorder | undefined): Properties {
	if (!border) return {};
	return {
		'--node-border-color': border.color,
		'--node-border-width': border.width,
		'--node-border-line': border.line
	};
}

export function isPolygon(shape: unknown): shape is Exclude<ShapeKind, 'rectangle' | 'ellipse'> {
	return isShapeKind(shape) && Object.hasOwn(SHAPE_POINTS, shape);
}

export function castsOutlineShadow(node: DocumentNode): boolean {
	return node.type === 'path' || (node.type === 'shape' && isPolygon(node.shape));
}

function listShadowProperties(node: DocumentNode, shadows: readonly ResolvedShadow[]): Properties {
	if (shadows.length === 0) return {};
	return castsOutlineShadow(node)
		? { '--node-filter': formatOutlineShadow(shadows) }
		: { '--node-shadow': formatBoxShadow(shadows) };
}

function listBoxClasses(node: DocumentNode, style: ResolvedStyle): string[] {
	const { background, border, radius, padding, shadows } = style;
	if (castsOutlineShadow(node)) return shadows.length > 0 ? ['outlined'] : [];
	if (!FRAME_BOX_TYPES.has(node.type)) return [];
	const own = Object.entries({ background, border, radius, padding })
		.filter(([, value]) => value)
		.map(([group]) => `own-${group}`);
	return own.length > 0 || shadows.length > 0 ? ['box', ...own] : [];
}

export function describeBox(node: DocumentNode | undefined): Box {
	const style = resolveNodeStyle(node);
	if (!node || node.style === undefined) return PLAIN_BOX;
	const drawsBackground = FRAME_BOX_TYPES.has(node.type);
	const background = drawsBackground ? style.background : undefined;
	return {
		classes: listBoxClasses(node, style),
		style: declareProperties({
			...listTypographyProperties(style.typography),
			'--node-color': background?.color,
			'--box-surface': findSurfaceColor(background),
			...listBorderProperties(style.border),
			'--node-radius': style.radius > 0 ? toDesignLength(style.radius) : DEFAULT_RADII[node.type],
			'--node-padding': style.padding > 0 ? style.padding : undefined,
			...listShadowProperties(node, style.shadows)
		}),
		tone: resolveBackgroundTone(background),
		paint: background?.gradient || background?.image ? background : undefined
	};
}

export function formatPolygon(shape: Exclude<ShapeKind, 'rectangle' | 'ellipse'>): string {
	const points = SHAPE_POINTS[shape].map(([x, y]) => `${toPercent(x)} ${toPercent(y)}`);
	return `polygon(${points.join(', ')})`;
}

function escapeUrl(url: string): string {
	return url.replace(
		UNSAFE_URL_CHARACTERS,
		(character) => `\\${character.codePointAt(0)?.toString(HEX_RADIX)} `
	);
}

function findSource(media: ResolvedMedia, width: number): string {
	const sources: readonly MediaSource[] = media.sources ?? [];
	const ordered = sources.toSorted((left, right) => left.width - right.width);
	return ordered.find((source) => source.width >= width)?.url ?? media.src;
}

export function findNaturalWidth(media: ResolvedMedia): number {
	return Math.max(media.width, ...(media.sources ?? []).map((source) => source.width));
}

export function formatTileImage(media: ResolvedMedia, scale: number): string {
	const width = findNaturalWidth(media) * scale;
	const candidates = [1, RETINA_DENSITY].map(
		(density) => `url("${escapeUrl(findSource(media, width * density))}") ${density}x`
	);
	return `image-set(${candidates.join(', ')})`;
}
