// SPDX-License-Identifier: AGPL-3.0-only

import type {
	Breakpoint,
	DocumentNode,
	Frame,
	Frames,
	FreeLayout,
	KnownNodeType,
	Layouts
} from './types.ts';

export const BREAKPOINTS: readonly Breakpoint[] = ['compact', 'medium', 'wide'];

const LAYOUT_CONTAINER_TYPES: ReadonlySet<string> = new Set<KnownNodeType>(['article']);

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

function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === 'object' && value !== null;
}

function isFiniteNumber(value: unknown): value is number {
	return typeof value === 'number' && Number.isFinite(value);
}

function isFreeLayout(layout: Record<string, unknown>): layout is FreeLayout {
	const { mode, width, height } = layout;
	return (
		mode === 'free' && isFiniteNumber(width) && isFiniteNumber(height) && width > 0 && height > 0
	);
}

function isFrame(frame: unknown): frame is Frame {
	if (!isRecord(frame)) return false;
	const { x, y, width, height, rotation, z } = frame;
	return (
		[x, y, width, height, z].every(isFiniteNumber) &&
		(rotation === undefined || isFiniteNumber(rotation))
	);
}

export function readLayouts(container: DocumentNode | undefined): Layouts | undefined {
	if (!container || !LAYOUT_CONTAINER_TYPES.has(container.type)) return undefined;
	const layouts: unknown = container.layouts;
	return isRecord(layouts) ? layouts : undefined;
}

export function resolveLayout(
	container: DocumentNode | undefined,
	breakpoint: Breakpoint
): ResolvedLayout | undefined {
	const layouts = readLayouts(container);
	for (const source of LAYOUT_SOURCES[breakpoint]) {
		const layout: unknown = layouts?.[source];
		if (!isRecord(layout)) continue;
		if (!isFreeLayout(layout)) return undefined;
		return { source, width: layout.width, height: layout.height };
	}
	return undefined;
}

export function resolveLayouts(container: DocumentNode | undefined): ResolvedLayouts {
	const resolved: ResolvedLayouts = {};
	for (const breakpoint of BREAKPOINTS) {
		const layout = resolveLayout(container, breakpoint);
		if (layout) resolved[breakpoint] = layout;
	}
	return resolved;
}

export function hasFreeLayout(container: DocumentNode | undefined): boolean {
	return Object.keys(resolveLayouts(container)).length > 0;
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
