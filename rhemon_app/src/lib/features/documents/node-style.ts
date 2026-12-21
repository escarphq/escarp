// SPDX-License-Identifier: AGPL-3.0-only

import { resolveColor } from './colors.ts';
import { MAX_GRADIENT_STOPS, MAX_SHADOWS } from './limits.ts';
import type {
	AssetId,
	BackgroundFit,
	DocumentNode,
	FontFamily,
	KnownNodeType,
	LineStyle,
	NodeStyle,
	TextAlign
} from './types.ts';

export type StyleGroup = Exclude<Extract<keyof NodeStyle, string>, number>;

export interface NumberRange {
	min: number;
	max: number;
}

export interface ResolvedTypography {
	font: FontFamily | undefined;
	size: number | undefined;
	weight: number | undefined;
	lineHeight: number | undefined;
	letterSpacing: number | undefined;
	align: TextAlign | undefined;
	paragraphSpacing: number | undefined;
	color: string | undefined;
}

export interface ResolvedStop {
	color: string;
	position: number;
}

export type ResolvedGradient =
	| { type: 'linear'; angle: number; stops: readonly ResolvedStop[] }
	| { type: 'radial'; x: number; y: number; radius: number; stops: readonly ResolvedStop[] };

export interface ResolvedBackgroundImage {
	media: AssetId;
	fit: BackgroundFit;
	x: number;
	y: number;
	scale: number;
	opacity: number;
}

export interface ResolvedBackground {
	color: string | undefined;
	gradient: ResolvedGradient | undefined;
	image: ResolvedBackgroundImage | undefined;
}

export type BorderLine = 'solid' | LineStyle;

export interface ResolvedBorder {
	color: string;
	width: number;
	line: BorderLine;
}

export interface ResolvedShadow {
	x: number;
	y: number;
	blur: number;
	spread: number;
	color: string;
}

export interface ResolvedStyle {
	typography: ResolvedTypography | undefined;
	background: ResolvedBackground | undefined;
	border: ResolvedBorder | undefined;
	radius: number;
	padding: number;
	shadows: readonly ResolvedShadow[];
}

const BOX_STYLES: readonly StyleGroup[] = [
	'typography',
	'background',
	'border',
	'radius',
	'padding',
	'shadows'
];

export const STYLE_GROUPS: Readonly<Partial<Record<KnownNodeType, readonly StyleGroup[]>>> = {
	article: ['background'],
	profile: ['background'],
	group: ['background', 'border', 'radius', 'shadows'],
	heading: BOX_STYLES,
	text: BOX_STYLES,
	facts: BOX_STYLES,
	table: BOX_STYLES,
	formula: BOX_STYLES,
	chart: ['background', 'border', 'radius', 'padding', 'shadows'],
	figure: ['border', 'radius', 'shadows'],
	shape: ['background', 'border', 'radius', 'shadows'],
	path: ['shadows']
};

export const STYLE_LIMITS = {
	fontSize: { min: 6, max: 400 },
	fontWeight: { min: 100, max: 900 },
	lineHeight: { min: 0.8, max: 4 },
	letterSpacing: { min: -0.2, max: 2 },
	paragraphSpacing: { min: 0, max: 400 },
	gradientAngle: { min: 0, max: 360 },
	gradientRadius: { min: 0, max: 4 },
	imageScale: { min: 0.05, max: 20 },
	borderWidth: { min: 0, max: 200 },
	radius: { min: 0, max: 2000 },
	padding: { min: 0, max: 1000 },
	shadowOffset: { min: -500, max: 500 },
	shadowBlur: { min: 0, max: 500 }
} as const satisfies Record<string, NumberRange>;

export const MIN_GRADIENT_STOPS = 2;

export const BACKGROUND_IMAGE_DEFAULTS = { x: 0.5, y: 0.5, scale: 1, opacity: 1 } as const;

const FONT_WEIGHT_STEP = 100;
const UNIT_INTERVAL: NumberRange = { min: 0, max: 1 };

const FONTS: ReadonlySet<unknown> = new Set<FontFamily>(['sans', 'reading', 'serif', 'mono']);
const ALIGNMENTS: ReadonlySet<unknown> = new Set<TextAlign>(['start', 'center', 'end', 'justify']);
const FITS: ReadonlySet<unknown> = new Set<BackgroundFit>(['cover', 'contain', 'tile']);
const LINES: ReadonlySet<unknown> = new Set<LineStyle>(['dashed', 'dotted']);

const UNSTYLED: ResolvedStyle = {
	typography: undefined,
	background: undefined,
	border: undefined,
	radius: 0,
	padding: 0,
	shadows: []
};

function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function readNumber(value: unknown, { min, max }: NumberRange): number | undefined {
	return typeof value === 'number' && value >= min && value <= max ? value : undefined;
}

function readPositive(value: unknown, range: NumberRange): number | undefined {
	return value === 0 ? undefined : readNumber(value, range);
}

function readChoice<Choice>(value: unknown, choices: ReadonlySet<unknown>): Choice | undefined {
	return choices.has(value) ? (value as Choice) : undefined;
}

function resolveTypography(value: unknown): ResolvedTypography | undefined {
	if (!isRecord(value)) return undefined;
	const weight = readNumber(value.weight, STYLE_LIMITS.fontWeight);
	return {
		font: readChoice<FontFamily>(value.font, FONTS),
		size: readNumber(value.size, STYLE_LIMITS.fontSize),
		weight: weight !== undefined && weight % FONT_WEIGHT_STEP === 0 ? weight : undefined,
		lineHeight: readNumber(value.lineHeight, STYLE_LIMITS.lineHeight),
		letterSpacing: readNumber(value.letterSpacing, STYLE_LIMITS.letterSpacing),
		align: readChoice<TextAlign>(value.align, ALIGNMENTS),
		paragraphSpacing: readNumber(value.paragraphSpacing, STYLE_LIMITS.paragraphSpacing),
		color: resolveColor(value.color)
	};
}

function resolveStops(value: unknown): ResolvedStop[] | undefined {
	if (!Array.isArray(value)) return undefined;
	if (value.length < MIN_GRADIENT_STOPS || value.length > MAX_GRADIENT_STOPS) return undefined;
	const stops: ResolvedStop[] = [];
	for (const stop of value) {
		if (!isRecord(stop)) return undefined;
		const color = resolveColor(stop.color);
		const position = readNumber(stop.position, UNIT_INTERVAL);
		if (color === undefined || position === undefined) return undefined;
		if (position < (stops.at(-1)?.position ?? 0)) return undefined;
		stops.push({ color, position });
	}
	return stops;
}

export function resolveGradient(value: unknown): ResolvedGradient | undefined {
	if (!isRecord(value)) return undefined;
	const stops = resolveStops(value.stops);
	if (!stops) return undefined;
	if (value.type === 'linear') {
		const angle = readNumber(value.angle, STYLE_LIMITS.gradientAngle);
		return angle === undefined ? undefined : { type: 'linear', angle, stops };
	}
	if (value.type !== 'radial') return undefined;
	const x = readNumber(value.x, UNIT_INTERVAL);
	const y = readNumber(value.y, UNIT_INTERVAL);
	const radius = readPositive(value.radius, STYLE_LIMITS.gradientRadius);
	if (x === undefined || y === undefined || radius === undefined) return undefined;
	return { type: 'radial', x, y, radius, stops };
}

function resolveBackgroundImage(value: unknown): ResolvedBackgroundImage | undefined {
	if (!isRecord(value) || typeof value.media !== 'string') return undefined;
	const fit = readChoice<BackgroundFit>(value.fit, FITS);
	if (!fit) return undefined;
	const { x, y, scale, opacity } = BACKGROUND_IMAGE_DEFAULTS;
	return {
		media: value.media,
		fit,
		x: readNumber(value.x, UNIT_INTERVAL) ?? x,
		y: readNumber(value.y, UNIT_INTERVAL) ?? y,
		scale: readNumber(value.scale, STYLE_LIMITS.imageScale) ?? scale,
		opacity: readNumber(value.opacity, UNIT_INTERVAL) ?? opacity
	};
}

function resolveBackground(value: unknown, acceptsColor: boolean): ResolvedBackground | undefined {
	if (!isRecord(value)) return undefined;
	const color = acceptsColor ? resolveColor(value.color) : undefined;
	const gradient = resolveGradient(value.gradient);
	const image = resolveBackgroundImage(value.image);
	return color || gradient || image ? { color, gradient, image } : undefined;
}

function resolveBorder(value: unknown): ResolvedBorder | undefined {
	if (!isRecord(value)) return undefined;
	const color = resolveColor(value.color);
	const width = readPositive(value.width, STYLE_LIMITS.borderWidth);
	if (color === undefined || width === undefined) return undefined;
	return { color, width, line: readChoice<LineStyle>(value.line, LINES) ?? 'solid' };
}

function resolveShadow(value: unknown): ResolvedShadow | undefined {
	if (!isRecord(value)) return undefined;
	const x = readNumber(value.x, STYLE_LIMITS.shadowOffset);
	const y = readNumber(value.y, STYLE_LIMITS.shadowOffset);
	const blur = readNumber(value.blur, STYLE_LIMITS.shadowBlur);
	const color = resolveColor(value.color);
	if (x === undefined || y === undefined || blur === undefined || color === undefined) {
		return undefined;
	}
	return { x, y, blur, spread: readNumber(value.spread, STYLE_LIMITS.shadowOffset) ?? 0, color };
}

function resolveShadows(value: unknown): ResolvedShadow[] {
	if (!Array.isArray(value)) return [];
	return value.slice(0, MAX_SHADOWS).flatMap((shadow) => resolveShadow(shadow) ?? []);
}

export function acceptsStyleGroup(node: DocumentNode, group: StyleGroup): boolean {
	if (group === 'radius' && node.type === 'shape') return node.shape === 'rectangle';
	return STYLE_GROUPS[node.type as KnownNodeType]?.includes(group) ?? false;
}

export function acceptsBackgroundColor(node: DocumentNode): boolean {
	return node.type !== 'shape' && acceptsStyleGroup(node, 'background');
}

export function resolveNodeStyle(node: DocumentNode | undefined): ResolvedStyle {
	const style = node?.style;
	if (!node || !isRecord(style)) return UNSTYLED;
	const read = (group: StyleGroup) => (acceptsStyleGroup(node, group) ? style[group] : undefined);
	return {
		typography: resolveTypography(read('typography')),
		background: resolveBackground(read('background'), acceptsBackgroundColor(node)),
		border: resolveBorder(read('border')),
		radius: readNumber(read('radius'), STYLE_LIMITS.radius) ?? 0,
		padding: readNumber(read('padding'), STYLE_LIMITS.padding) ?? 0,
		shadows: resolveShadows(read('shadows'))
	};
}
