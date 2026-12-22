// SPDX-License-Identifier: AGPL-3.0-only

import {
	resolveFrame,
	type ResolvedLayout,
	type ResolvedLayouts
} from '#lib/features/documents/layout.ts';
import type { ResolvedBackgroundImage } from '#lib/features/documents/node-style.ts';
import type {
	Breakpoint,
	Frame,
	Frames,
	ImageCrop,
	ImageFit
} from '#lib/features/documents/types.ts';
import type { ResolvedMedia } from './media.ts';

export interface FigureImageView {
	crop: ImageCrop | undefined;
	fit: ImageFit;
	ratio: number;
}

const FACTOR_PRECISION = 10000;

interface ViewportRange {
	breakpoint: Breakpoint;
	condition: string | undefined;
	containerWidth: string;
	flowWidth: string;
	growsToDesign?: boolean;
}

const VIEWPORT_RANGES: readonly ViewportRange[] = [
	{
		breakpoint: 'wide',
		condition: '(min-width: 96rem)',
		containerWidth: '81rem',
		flowWidth: '18rem',
		growsToDesign: true
	},
	{
		breakpoint: 'wide',
		condition: '(min-width: 84rem)',
		containerWidth: '81rem',
		flowWidth: '18rem'
	},
	{
		breakpoint: 'wide',
		condition: '(min-width: 67rem)',
		containerWidth: '(100vw - 3rem)',
		flowWidth: '18rem'
	},
	{
		breakpoint: 'medium',
		condition: '(min-width: 42rem)',
		containerWidth: '(100vw - 3rem)',
		flowWidth: '18rem'
	},
	{
		breakpoint: 'compact',
		condition: undefined,
		containerWidth: '(100vw - 2rem)',
		flowWidth: 'calc(100vw - 2rem)'
	}
];

export const CLASSIC_FIGURE_SIZES = [
	'(min-width: 84rem) 21.5rem',
	'(min-width: 67rem) calc((100vw - 19rem) * 0.33)',
	'(min-width: 48rem) calc((100vw - 3rem) * 0.33)',
	'calc(100vw - 2rem)'
].join(', ');

function growToDesign(containerWidth: string, layout: ResolvedLayout | undefined): string {
	return layout ? `max(${containerWidth}, min(${layout.width}px, 100vw - 3rem))` : containerWidth;
}

function resolveContainerWidth(range: ViewportRange, layouts: ResolvedLayouts): string {
	return range.growsToDesign
		? growToDesign(range.containerWidth, layouts[range.breakpoint])
		: range.containerWidth;
}

function frameShare(
	frames: Frames | undefined,
	layouts: ResolvedLayouts,
	breakpoint: Breakpoint
): number | undefined {
	const layout = layouts[breakpoint];
	const frame = layout && resolveFrame(frames, layout);
	if (!layout || !frame || frame.width <= 0) return undefined;
	return roundShare(frame.width / layout.width);
}

function roundShare(share: number): number {
	return Math.round(share * 10000) / 10000;
}

function coverShare(media: ResolvedMedia, frame: Frame | undefined): number {
	if (!frame || frame.width <= 0) return 1;
	return Math.max((media.width / media.height) * (frame.height / frame.width), 1);
}

function frameRatio(
	frames: Frames | undefined,
	layouts: ResolvedLayouts,
	breakpoint: Breakpoint
): number | undefined {
	const layout = layouts[breakpoint];
	const frame = layout && resolveFrame(frames, layout);
	return frame && frame.height > 0 ? frame.width / frame.height : undefined;
}

export function measureDrawnScale(view: FigureImageView, boxRatio: number | undefined): number {
	const { crop, fit, ratio } = view;
	const widthScale = 1 / (crop?.width ?? 1);
	if (boxRatio === undefined) return widthScale;
	const heightScale = ratio / (boxRatio * (crop?.height ?? 1));
	return fit === 'contain' ? Math.min(widthScale, heightScale) : Math.max(widthScale, heightScale);
}

function roundScale(scale: number): number {
	return Math.round(scale * FACTOR_PRECISION) / FACTOR_PRECISION;
}

export function formatFigureSizes(
	frames: Frames | undefined,
	layouts: ResolvedLayouts,
	view?: FigureImageView
): string {
	return VIEWPORT_RANGES.map((range) => {
		const { breakpoint, condition, flowWidth } = range;
		const containerWidth = resolveContainerWidth(range, layouts);
		const share = frameShare(frames, layouts, breakpoint);
		const box = share === undefined ? flowWidth : `calc(${containerWidth} * ${share})`;
		const boxRatio = share === undefined ? undefined : frameRatio(frames, layouts, breakpoint);
		const scale = view ? roundScale(measureDrawnScale(view, boxRatio)) : 1;
		const width = scale === 1 ? box : `calc(${box} * ${scale})`;
		return condition ? `${condition} ${width}` : width;
	}).join(', ');
}

export function formatBackgroundSizes(
	media: ResolvedMedia,
	image: ResolvedBackgroundImage,
	frames: Frames | undefined,
	layouts: ResolvedLayouts = {}
): string {
	return VIEWPORT_RANGES.map((range) => {
		const { breakpoint, condition } = range;
		const containerWidth = resolveContainerWidth(range, layouts);
		const layout = layouts[breakpoint];
		const frame = layout && resolveFrame(frames, layout);
		const cover = image.fit === 'cover' ? coverShare(media, frame) : 1;
		const share = (frameShare(frames, layouts, breakpoint) ?? 1) * cover * image.scale;
		const width = `calc(${containerWidth} * ${roundShare(share)})`;
		return condition ? `${condition} ${width}` : width;
	}).join(', ');
}
