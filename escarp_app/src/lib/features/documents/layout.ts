// SPDX-License-Identifier: AGPL-3.0-only

import type { Breakpoint, CanvasLayout, Frame, Frames, Layouts } from './types.ts';

export const BREAKPOINTS: readonly Breakpoint[] = ['compact', 'medium', 'wide'];

const LAYOUT_SOURCES: Readonly<Record<Breakpoint, readonly Breakpoint[]>> = {
	compact: ['compact'],
	medium: ['medium', 'wide'],
	wide: ['wide']
};

export interface ResolvedLayout {
	source: Breakpoint;
	width: number;
	height: number;
}

export type ResolvedLayouts = Partial<Record<Breakpoint, ResolvedLayout>>;

function isFiniteNumber(value: unknown): value is number {
	return typeof value === 'number' && Number.isFinite(value);
}

function isCanvasLayout(layout: unknown): layout is CanvasLayout {
	if (typeof layout !== 'object' || layout === null) return false;
	const { width, height } = layout as Record<string, unknown>;
	return isFiniteNumber(width) && isFiniteNumber(height) && width > 0 && height > 0;
}

function isFrame(frame: unknown): frame is Frame {
	if (typeof frame !== 'object' || frame === null) return false;
	const { x, y, width, height, rotation, z } = frame as Record<string, unknown>;
	return (
		[x, y, width, height, z].every(isFiniteNumber) &&
		(rotation === undefined || isFiniteNumber(rotation))
	);
}

export function resolveLayout(
	layouts: Layouts | undefined,
	breakpoint: Breakpoint
): ResolvedLayout | undefined {
	for (const source of LAYOUT_SOURCES[breakpoint]) {
		const layout: unknown = layouts?.[source];
		if (isCanvasLayout(layout)) return { source, width: layout.width, height: layout.height };
	}
	return undefined;
}

export function hasFreeLayout(layouts: Layouts | undefined): boolean {
	return BREAKPOINTS.some((breakpoint) => resolveLayout(layouts, breakpoint) !== undefined);
}

export function resolveLayouts(layouts: Layouts | undefined): ResolvedLayouts {
	const resolved: ResolvedLayouts = {};
	for (const breakpoint of BREAKPOINTS) {
		const layout = resolveLayout(layouts, breakpoint);
		if (layout) resolved[breakpoint] = layout;
	}
	return resolved;
}

export function resolveFrame(
	frames: Frames | undefined,
	layout: ResolvedLayout
): Frame | undefined {
	const frame: unknown = frames?.[layout.source];
	return isFrame(frame) ? frame : undefined;
}

export function canonicalizeFrame(frame: Frame): Frame {
	const rotation = Math.round(frame.rotation ?? 0);
	const canonical: Frame = {
		...frame,
		x: Math.round(frame.x),
		y: Math.round(frame.y),
		width: Math.round(frame.width),
		height: Math.round(frame.height),
		z: Math.round(frame.z)
	};
	if (rotation === 0) delete canonical.rotation;
	else canonical.rotation = rotation;
	return canonical;
}
