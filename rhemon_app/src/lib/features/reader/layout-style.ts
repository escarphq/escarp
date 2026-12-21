// SPDX-License-Identifier: AGPL-3.0-only

import {
	BREAKPOINTS,
	resolveFrame,
	type ResolvedAutoLayouts,
	type ResolvedLayouts
} from '#lib/features/documents/layout.ts';
import type {
	AutoAlign,
	AutoDirection,
	Breakpoint,
	Frame,
	Frames
} from '#lib/features/documents/types.ts';
import type { BreakpointLengths } from './context.ts';

export type PlacedFrames = Partial<Record<Breakpoint, Frame>>;

const FLEX_ALIGNMENTS: Readonly<Record<AutoAlign, string>> = {
	start: 'flex-start',
	center: 'center',
	end: 'flex-end',
	stretch: 'stretch'
};

const ITEM_FLEX: Readonly<Record<AutoDirection, string>> = {
	row: '1 1 0',
	column: 'none'
};

const GROUP_ITEM_SIZE: Readonly<Record<AutoDirection, string>> = {
	row: 'auto',
	column: '100%'
};

const NO_LENGTHS: BreakpointLengths = {};

function declare(properties: Record<string, number | string>): string {
	return Object.entries(properties)
		.map(([name, value]) => `${name}: ${value}`)
		.join('; ');
}

export function listFreeLayoutClasses(layouts: ResolvedLayouts): string[] {
	return BREAKPOINTS.filter((breakpoint) => layouts[breakpoint]).map(
		(breakpoint) => `free-${breakpoint}`
	);
}

export function formatCanvasStyle(
	layouts: ResolvedLayouts,
	heights: BreakpointLengths = NO_LENGTHS
): string {
	const properties: Record<string, number> = {};
	for (const breakpoint of BREAKPOINTS) {
		const layout = layouts[breakpoint];
		if (!layout) continue;
		properties[`--${breakpoint}-canvas-width`] = layout.width;
		properties[`--${breakpoint}-canvas-height`] = heights[breakpoint] ?? layout.height;
		if (layout.paddingBottom > 0) {
			properties[`--${breakpoint}-canvas-padding`] = layout.paddingBottom;
		}
	}
	return declare(properties);
}

export function formatPlacedFrames(
	frames: PlacedFrames,
	trims: BreakpointLengths = NO_LENGTHS
): string {
	const properties: Record<string, number> = {};
	for (const breakpoint of BREAKPOINTS) {
		const frame = frames[breakpoint];
		if (!frame) continue;
		properties[`--${breakpoint}-x`] = frame.x;
		properties[`--${breakpoint}-y`] = frame.y;
		properties[`--${breakpoint}-width`] = frame.width;
		properties[`--${breakpoint}-height`] = frame.height;
		properties[`--${breakpoint}-rotation`] = frame.rotation ?? 0;
		properties[`--${breakpoint}-z`] = Math.round(frame.z);
		const trim = trims[breakpoint];
		if (trim) properties[`--${breakpoint}-trim`] = trim;
	}
	return declare(properties);
}

export function formatFrameStyle(
	frames: Frames | undefined,
	layouts: ResolvedLayouts,
	trims?: BreakpointLengths
): string {
	const placed: PlacedFrames = {};
	for (const breakpoint of BREAKPOINTS) {
		const layout = layouts[breakpoint];
		const frame = layout && resolveFrame(frames, layout);
		if (frame) placed[breakpoint] = frame;
	}
	return formatPlacedFrames(placed, trims);
}

export function listPlacedClasses(frames: Frames | undefined, layouts: ResolvedLayouts): string[] {
	return BREAKPOINTS.filter((breakpoint) => {
		const layout = layouts[breakpoint];
		return layout !== undefined && resolveFrame(frames, layout) !== undefined;
	}).map((breakpoint) => `placed-${breakpoint}`);
}

export function listGroupLayoutClasses(free: ResolvedLayouts, auto: ResolvedAutoLayouts): string[] {
	return BREAKPOINTS.flatMap((breakpoint) => {
		if (free[breakpoint]) return [`group-free-${breakpoint}`];
		if (auto[breakpoint]) return [`group-auto-${breakpoint}`];
		return [];
	});
}

export function formatGroupStyle(
	free: ResolvedLayouts,
	auto: ResolvedAutoLayouts,
	heights: BreakpointLengths = NO_LENGTHS
): string {
	const properties: Record<string, number | string> = {};
	for (const breakpoint of BREAKPOINTS) {
		const freeLayout = free[breakpoint];
		if (freeLayout) {
			properties[`--${breakpoint}-group-width`] = freeLayout.width;
			properties[`--${breakpoint}-group-height`] = heights[breakpoint] ?? freeLayout.height;
		}
		const autoLayout = auto[breakpoint];
		if (autoLayout) {
			properties[`--${breakpoint}-direction`] = autoLayout.direction;
			properties[`--${breakpoint}-gap`] = autoLayout.gap;
			properties[`--${breakpoint}-padding`] = autoLayout.padding;
			properties[`--${breakpoint}-align`] = FLEX_ALIGNMENTS[autoLayout.align];
			properties[`--${breakpoint}-item-flex`] = ITEM_FLEX[autoLayout.direction];
			properties[`--${breakpoint}-group-item-size`] = GROUP_ITEM_SIZE[autoLayout.direction];
		}
	}
	return declare(properties);
}
