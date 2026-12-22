// SPDX-License-Identifier: AGPL-3.0-only

import { resolveConnectorLayer } from '#lib/features/documents/connectors.ts';
import { BREAKPOINTS, canonicalizeFrame, resolveLayout } from '#lib/features/documents/layout.ts';
import { setFrame, type Operation } from '#lib/features/documents/operations.ts';
import type {
	ArticleDocument,
	Breakpoint,
	DocumentNode,
	Frame,
	Frames,
	NodeId,
	ShapeKind,
	ShapeNode
} from '#lib/features/documents/types.ts';
import { transferTop } from './document-end.ts';
import type { Point } from './geometry.ts';
import { DEFAULT_ACCENT_FILL } from '../style/default-colors.ts';

export const NEW_SHAPE_SIZE = 160;
export const NEW_SHAPE_FILL = DEFAULT_ACCENT_FILL;

export function translateFrames(
	frames: ReadonlyMap<NodeId, Frame>,
	breakpoint: Breakpoint,
	offset: Point
): Operation[] {
	return [...frames].map(([id, frame]) =>
		setFrame(
			id,
			breakpoint,
			canonicalizeFrame({ ...frame, x: frame.x + offset.x, y: frame.y + offset.y })
		)
	);
}

export function findTopZ(document: ArticleDocument, breakpoint: Breakpoint): number {
	let top = -1;
	for (const node of Object.values(document.nodes)) {
		if (node.type === 'connector') top = Math.max(top, resolveConnectorLayer(node));
		const frame = (node.frames as Frames | undefined)?.[breakpoint];
		if (frame && Number.isFinite(frame.z)) top = Math.max(top, frame.z);
	}
	return top;
}

function listOwnLayouts(container: DocumentNode | undefined) {
	return BREAKPOINTS.flatMap((breakpoint) => {
		const layout = resolveLayout(container, breakpoint);
		return layout?.source === breakpoint ? [layout] : [];
	});
}

export function createShape(
	document: ArticleDocument,
	containerId: NodeId,
	shape: ShapeKind,
	activeBreakpoint: Breakpoint,
	center: Point
): ShapeNode {
	const layouts = listOwnLayouts(document.nodes[containerId]);
	const active = layouts.find((layout) => layout.source === activeBreakpoint);
	const activeTop = center.y - NEW_SHAPE_SIZE / 2;
	const topIn = transferTop(document, containerId, active, activeTop);
	const frames: Frames = {};
	for (const layout of layouts) {
		const ratio = active ? layout.width / active.width : 1;
		const size = Math.min(NEW_SHAPE_SIZE, layout.width);
		frames[layout.source] = canonicalizeFrame({
			x: Math.min(Math.max(center.x * ratio - size / 2, 0), layout.width - size),
			y: topIn(layout, Math.max(center.y * ratio - size / 2, 0)),
			width: size,
			height: size,
			z: findTopZ(document, layout.source) + 1
		});
	}
	return { type: 'shape', shape, fill: NEW_SHAPE_FILL, frames };
}
