// SPDX-License-Identifier: AGPL-3.0-only

import type { NodeId } from '#lib/features/documents/types.ts';
import type { CanvasEditor } from '../canvas-editor.svelte.ts';
import { boundingRect, unionRects, type Point, type Rect } from '../geometry.ts';
import type { Size, Viewport } from '../viewport.svelte.ts';

export interface ViewportPlacement {
	zoom: number;
	x: number;
	y: number;
}

const FRAMING_PADDING = 48;

export function fitRectZoom(view: Size, rect: Rect, padding: number): number {
	const width = Math.max(view.width - 2 * padding, 1);
	const height = Math.max(view.height - 2 * padding, 1);
	return Math.min(width / Math.max(rect.width, 1), height / Math.max(rect.height, 1));
}

export function centerRect(view: Size, rect: Rect, zoom: number): Point {
	return {
		x: view.width / 2 - (rect.x + rect.width / 2) * zoom,
		y: view.height / 2 - (rect.y + rect.height / 2) * zoom
	};
}

function isRectVisible(view: Size, placement: ViewportPlacement, rect: Rect): boolean {
	const left = placement.x + rect.x * placement.zoom;
	const top = placement.y + rect.y * placement.zoom;
	return (
		left >= 0 &&
		top >= 0 &&
		left + rect.width * placement.zoom <= view.width &&
		top + rect.height * placement.zoom <= view.height
	);
}

export function revealRect(
	view: Size,
	placement: ViewportPlacement,
	rect: Rect,
	padding: number
): ViewportPlacement {
	if (isRectVisible(view, placement, rect)) return placement;
	const zoom = Math.min(placement.zoom, fitRectZoom(view, rect, padding));
	return { zoom, ...centerRect(view, rect, zoom) };
}

function placeViewport(viewport: Viewport, rect: Rect, zoom: number) {
	viewport.zoomAt(viewport.center(), zoom);
	const position = centerRect(viewport, rect, viewport.zoom);
	viewport.x = position.x;
	viewport.y = position.y;
}

export function measureNodeBounds(editor: CanvasEditor, ids: readonly NodeId[]): Rect | undefined {
	return unionRects(
		ids.flatMap((id) => {
			const box = editor.boxes.get(id);
			return box ? [boundingRect(box)] : [];
		})
	);
}

function toStageRect(editor: CanvasEditor, rect: Rect): Rect {
	const { origin } = editor.measurement;
	return {
		x: origin.x + rect.x * editor.designScale,
		y: origin.y + rect.y * editor.designScale,
		width: rect.width * editor.designScale,
		height: rect.height * editor.designScale
	};
}

export function zoomToNodes(editor: CanvasEditor, ids: readonly NodeId[]): boolean {
	const bounds = measureNodeBounds(editor, ids);
	if (!bounds) return false;
	const { viewport } = editor;
	const rect = toStageRect(editor, bounds);
	placeViewport(viewport, rect, fitRectZoom(viewport, rect, FRAMING_PADDING));
	return true;
}

export function revealNodes(editor: CanvasEditor, ids: readonly NodeId[]): boolean {
	const bounds = measureNodeBounds(editor, ids);
	if (!bounds) return false;
	const { viewport } = editor;
	const rect = toStageRect(editor, bounds);
	const current = { zoom: viewport.zoom, x: viewport.x, y: viewport.y };
	const placement = revealRect(viewport, current, rect, FRAMING_PADDING);
	if (placement !== current) placeViewport(viewport, rect, placement.zoom);
	return true;
}
