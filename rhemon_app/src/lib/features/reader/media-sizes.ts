// SPDX-License-Identifier: AGPL-3.0-only

import { resolveFrame, type ResolvedLayouts } from '#lib/features/documents/layout.ts';
import type { Breakpoint, Frames } from '#lib/features/documents/types.ts';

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
	return Math.round((frame.width / layout.width) * 10000) / 10000;
}

export function formatFigureSizes(frames: Frames | undefined, layouts: ResolvedLayouts): string {
	return VIEWPORT_RANGES.map(({ breakpoint, condition, containerWidth, flowWidth }) => {
		const share = frameShare(frames, layouts, breakpoint);
		const width = share === undefined ? flowWidth : `calc(${containerWidth} * ${share})`;
		return condition ? `${condition} ${width}` : width;
	}).join(', ');
}
