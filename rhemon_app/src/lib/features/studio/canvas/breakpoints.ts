// SPDX-License-Identifier: AGPL-3.0-only

import { getLocale } from '#lib/paraglide/runtime.js';
import { m } from '#lib/paraglide/messages.js';
import type { Breakpoint } from '#lib/features/documents/types.ts';
import type { HeightLimitProblem } from '../core/document-height.ts';

export interface WidthRange {
	min: number;
	end: number | undefined;
}

export type WidthDirection = 'below' | 'above';

export interface CanvasWidthMismatch {
	breakpoint: Breakpoint;
	width: number;
	direction: WidthDirection;
	renderedAs: Breakpoint;
}

const ROOT_FONT_SIZE = 16;
const MEDIUM_MIN_REM = 40;
const WIDE_MIN_REM = 64;

const MEDIUM_MIN_WIDTH = MEDIUM_MIN_REM * ROOT_FONT_SIZE;
const WIDE_MIN_WIDTH = WIDE_MIN_REM * ROOT_FONT_SIZE;
const WHOLE_PIXEL = 1;

export const BREAKPOINT_LABELS: Readonly<Record<Breakpoint, string>> = {
	get wide() {
		return m.studio_breakpoint_wide();
	},
	get medium() {
		return m.studio_breakpoint_medium();
	},
	get compact() {
		return m.studio_breakpoint_compact();
	}
};

export const BREAKPOINT_RANGES: Readonly<Record<Breakpoint, WidthRange>> = {
	compact: { min: 0, end: MEDIUM_MIN_WIDTH },
	medium: { min: MEDIUM_MIN_WIDTH, end: WIDE_MIN_WIDTH },
	wide: { min: WIDE_MIN_WIDTH, end: undefined }
};

export function findBreakpointForWidth(width: number): Breakpoint {
	if (width >= WIDE_MIN_WIDTH) return 'wide';
	return width >= MEDIUM_MIN_WIDTH ? 'medium' : 'compact';
}

export function describeBreakpointRange(breakpoint: Breakpoint): string {
	const { min, end } = BREAKPOINT_RANGES[breakpoint];
	if (end === undefined) return m.studio_breakpoint_range_from({ min });
	if (min === 0) return m.studio_breakpoint_range_below({ end });
	return m.studio_breakpoint_range_between({ min, last: end - WHOLE_PIXEL });
}

export function findCanvasWidthMismatch(
	breakpoint: Breakpoint,
	width: number
): CanvasWidthMismatch | undefined {
	const renderedAs = findBreakpointForWidth(width);
	if (renderedAs === breakpoint) return undefined;
	const direction = width < BREAKPOINT_RANGES[breakpoint].min ? 'below' : 'above';
	return { breakpoint, width, direction, renderedAs };
}

export function describeCanvasWidthMismatch(mismatch: CanvasWidthMismatch): string {
	const label = BREAKPOINT_LABELS[mismatch.breakpoint];
	const range = describeBreakpointRange(mismatch.breakpoint);
	return m.studio_breakpoint_width_mismatch({
		label,
		width: mismatch.width,
		direction: mismatch.direction,
		range,
		renderedAs: BREAKPOINT_LABELS[mismatch.renderedAs]
	});
}

function formatPixels(pixels: number): string {
	return `${pixels.toLocaleString(getLocale())} px`;
}

export function describeTooTallCanvas(breakpoint: Breakpoint, limit: number): string {
	return m.studio_breakpoint_too_tall({
		label: BREAKPOINT_LABELS[breakpoint],
		limit: formatPixels(limit)
	});
}

export function describeHeightProblem({ breakpoint, limit }: HeightLimitProblem): string {
	return m.studio_breakpoint_height_not_applied({
		label: BREAKPOINT_LABELS[breakpoint],
		limit: formatPixels(limit)
	});
}
