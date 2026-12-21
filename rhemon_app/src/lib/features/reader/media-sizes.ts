// SPDX-License-Identifier: AGPL-3.0-only

import { resolveFrame, type ResolvedLayouts } from '#lib/features/documents/layout.ts';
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
}

const VIEWPORT_RANGES: readonly ViewportRange[] = [
	{
		breakpoint: 'wide',
		condition: '(min-width: 72rem)',
		containerWidth: '69rem',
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

function measureDrawnScale(view: FigureImageView, boxRatio: number | undefined): number {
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
	return VIEWPORT_RANGES.map(({ breakpoint, condition, containerWidth, flowWidth }) => {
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
	return VIEWPORT_RANGES.map(({ breakpoint, condition, containerWidth }) => {
		const layout = layouts[breakpoint];
		const frame = layout && resolveFrame(frames, layout);
		const cover = image.fit === 'cover' ? coverShare(media, frame) : 1;
		const share = (frameShare(frames, layouts, breakpoint) ?? 1) * cover * image.scale;
		const width = `calc(${containerWidth} * ${roundShare(share)})`;
		return condition ? `${condition} ${width}` : width;
	}).join(', ');
}
