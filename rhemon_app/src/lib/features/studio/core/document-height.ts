// SPDX-License-Identifier: AGPL-3.0-only

import {
	getMaxCanvasHeight,
	measureCanvases,
	type ElementExtent,
	type MeasuredCanvas
} from '#lib/features/documents/canvas-height.ts';
import { AUTO_LAYOUT_SPACING_MAX, readLayouts } from '#lib/features/documents/layout.ts';
import { setNodeField, type Operation } from '#lib/features/documents/operations.ts';
import type { ArticleDocument, Breakpoint, NodeId } from '#lib/features/documents/types.ts';

export interface HeightLimitProblem {
	breakpoint: Breakpoint;
	limit: number;
}

interface LayoutChange {
	height?: number;
	paddingBottom?: number;
}

const MAX_KEPT_SPACE = 120;
const SPACE_BELOW_BANDS = 24;

export function findCanvas(
	document: ArticleDocument,
	container: NodeId,
	breakpoint: Breakpoint
): MeasuredCanvas | undefined {
	return measureCanvases(document).find(
		(canvas) => canvas.container === container && canvas.breakpoint === breakpoint
	);
}

function listOwnCanvases(document: ArticleDocument): MeasuredCanvas[] {
	return measureCanvases(document).filter(
		({ container, breakpoint, layout }) =>
			container === document.root && layout.source === breakpoint
	);
}

function listFramedExtents({ extents }: MeasuredCanvas): ElementExtent[] {
	return extents.filter((extent) => !extent.spansCanvas);
}

function findLowestBottom(extents: readonly ElementExtent[]): number {
	return extents.reduce((lowest, extent) => Math.max(lowest, extent.bottom), -Infinity);
}

function measureSpaceBelow(canvas: MeasuredCanvas): number {
	const framed = listFramedExtents(canvas);
	if (framed.length === 0) return SPACE_BELOW_BANDS;
	const endsWithBand = canvas.extents.some(
		(extent) => extent.spansCanvas && extent.bottom >= canvas.height
	);
	if (endsWithBand) return SPACE_BELOW_BANDS;
	const space = canvas.height - findLowestBottom(framed);
	const topmost = Math.min(...framed.map(({ frame }) => frame.y));
	return Math.min(space, Math.max(topmost, MAX_KEPT_SPACE), AUTO_LAYOUT_SPACING_MAX);
}

function findKeptPadding(
	before: MeasuredCanvas,
	after: MeasuredCanvas,
	limit: number
): number | undefined {
	if (before.layout.paddingBottom > 0 || after.layout.paddingBottom > 0) return undefined;
	const lowest = findLowestBottom(listFramedExtents(after));
	if (lowest <= before.height) return undefined;
	const space = Math.floor(Math.min(measureSpaceBelow(before), limit - lowest));
	const endsWithBand = after.extents.some(
		(extent) => extent.spansCanvas && extent.bottom >= Math.max(lowest, before.height)
	);
	if (space <= 0 || endsWithBand || lowest + space <= after.height) return undefined;
	return space;
}

function applyLayoutChanges(
	document: ArticleDocument,
	changes: ReadonlyMap<Breakpoint, LayoutChange>
): Operation[] {
	const layouts = readLayouts(document.nodes[document.root]);
	if (!layouts || changes.size === 0) return [];
	const next: Record<string, unknown> = { ...layouts };
	for (const [breakpoint, change] of changes) {
		next[breakpoint] = { ...layouts[breakpoint], ...change };
	}
	return [setNodeField(document.root, 'layouts', next)];
}

export function keepSpaceBelow(before: ArticleDocument, after: ArticleDocument): Operation[] {
	const limit = getMaxCanvasHeight(after);
	const changes = new Map<Breakpoint, LayoutChange>();
	for (const canvas of listOwnCanvases(after)) {
		const previous = findCanvas(before, canvas.container, canvas.breakpoint);
		if (previous?.layout.source !== canvas.layout.source) continue;
		const paddingBottom = findKeptPadding(previous, canvas, limit);
		if (paddingBottom !== undefined) changes.set(canvas.breakpoint, { paddingBottom });
	}
	return applyLayoutChanges(after, changes);
}

export function holdHeights(before: ArticleDocument, after: ArticleDocument): Operation[] {
	const changes = new Map<Breakpoint, LayoutChange>();
	for (const canvas of listOwnCanvases(after)) {
		const previous = findCanvas(before, canvas.container, canvas.breakpoint);
		if (previous?.layout.source !== canvas.layout.source) continue;
		if (canvas.height < previous.height) {
			changes.set(canvas.breakpoint, { height: previous.height });
		}
	}
	return applyLayoutChanges(after, changes);
}

export function findHeightLimitProblem(
	before: ArticleDocument,
	after: ArticleDocument
): HeightLimitProblem | undefined {
	const limit = getMaxCanvasHeight(after);
	for (const canvas of measureCanvases(after)) {
		if (canvas.renderedHeight <= limit) continue;
		const previous = findCanvas(before, canvas.container, canvas.breakpoint);
		if (previous && canvas.renderedHeight <= previous.renderedHeight) continue;
		return { breakpoint: canvas.layout.source, limit };
	}
	return undefined;
}
