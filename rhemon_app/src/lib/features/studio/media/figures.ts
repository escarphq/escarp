// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import type { Breakpoint, NodeId } from '#lib/features/documents/types.ts';
import type { LibraryMedia } from '#lib/features/media/library-api.ts';
import type { CanvasEditor } from '../canvas/canvas-editor.svelte.ts';
import type { Point, Rect } from '../canvas/geometry.ts';
import { placeInsertion, type Insertion, type InsertionTarget } from '../canvas/placement.ts';
import type { Size } from '../canvas/viewport.svelte.ts';
import type { CreateId } from '../panels/insert/blueprints.ts';

export const CREDIT_HEIGHT = 24;
export const DEFAULT_IMAGE_SIZE: Size = { width: 640, height: 480 };
const MAX_FIGURE_SIZE: Size = { width: 640, height: 720 };
const MIN_FIGURE_WIDTH = 160;

export interface FigureSpot {
	containerId: NodeId;
	breakpoint: Breakpoint;
	center: Point;
	available: Size;
}

export type InsertionSpot = FigureSpot | NodeId;

export function fitFigure(image: Size, available: Size): Size {
	const ratio = image.width / image.height;
	const preferred = Math.max(Math.min(image.width, MAX_FIGURE_SIZE.width), MIN_FIGURE_WIDTH);
	const tallest = Math.max(Math.min(available.height, MAX_FIGURE_SIZE.height) - CREDIT_HEIGHT, 1);
	const width = Math.max(Math.min(preferred, available.width, tallest * ratio), 1);
	return { width: Math.round(width), height: Math.round(width / ratio) + CREDIT_HEIGHT };
}

export function readImageSize(media: LibraryMedia): Size {
	const { width, height } = media;
	return width && height ? { width, height } : DEFAULT_IMAGE_SIZE;
}

export function locateFigure(image: Size, spot: FigureSpot): Rect {
	const size = fitFigure(image, spot.available);
	return { x: spot.center.x - size.width / 2, y: spot.center.y - size.height / 2, ...size };
}

export function createFigureInsertion(media: LibraryMedia, createId: CreateId): Insertion {
	const nodeId = createId();
	const image = readImageSize(media);
	return {
		label: m.studio_command_insert_image(),
		nodeId,
		nodes: { [nodeId]: { type: 'figure', media: media.id, alt: '' } },
		placed: [{ id: nodeId, measure: (available) => fitFigure(image, available) }]
	};
}

export function findFigureSpot(editor: CanvasEditor, center: Point): FigureSpot | undefined {
	const { layout, editable, scope, breakpoint } = editor;
	if (!layout || !editable) return undefined;
	const available = { width: layout.width, height: Infinity };
	return { containerId: scope, breakpoint, center, available };
}

export function insertFigure(
	editor: CanvasEditor,
	media: LibraryMedia,
	target: InsertionSpot,
	createId: CreateId
): NodeId | undefined {
	const insertion = createFigureInsertion(media, createId);
	const destination: InsertionTarget =
		typeof target === 'string'
			? { containerId: target }
			: {
					containerId: target.containerId,
					position: {
						breakpoint: target.breakpoint,
						area: locateFigure(readImageSize(media), target)
					}
				};
	const transaction = placeInsertion(editor.store.committedDocument, insertion, destination);
	if (transaction.operations.length === 0) return undefined;
	return editor.store.commit(transaction) ? insertion.nodeId : undefined;
}
