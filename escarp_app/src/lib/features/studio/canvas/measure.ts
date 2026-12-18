// SPDX-License-Identifier: AGPL-3.0-only

import type { NodeId } from '#lib/features/documents/types.ts';
import type { Box, Point, Rect } from './geometry.ts';

export interface StageMeasurement {
	origin: Point;
	rects: ReadonlyMap<NodeId, Rect>;
	width: number;
	height: number;
}

export const NODE_ID_ATTRIBUTE = 'data-node-id';

export const EMPTY_MEASUREMENT: StageMeasurement = {
	origin: { x: 0, y: 0 },
	rects: new Map(),
	width: 0,
	height: 0
};

function offsetWithin(element: Element, ancestor: HTMLElement): Point | undefined {
	let x = 0;
	let y = 0;
	let current: Element | null = element;
	while (current !== ancestor) {
		if (!(current instanceof HTMLElement)) return undefined;
		x += current.offsetLeft;
		y += current.offsetTop;
		current = current.offsetParent;
	}
	return { x, y };
}

export function measureStage(stage: HTMLElement, scale: number): StageMeasurement {
	const rects = new Map<NodeId, Rect>();
	let origin: Point | undefined;
	for (const element of stage.querySelectorAll<HTMLElement>(`[${NODE_ID_ATTRIBUTE}]`)) {
		const id = element.getAttribute(NODE_ID_ATTRIBUTE);
		const canvas = element.offsetParent;
		if (id === null || canvas === null) continue;
		origin ??= offsetWithin(canvas, stage);
		const offset = offsetWithin(element, stage);
		if (!origin || !offset) continue;
		rects.set(id, {
			x: (offset.x - origin.x) / scale,
			y: (offset.y - origin.y) / scale,
			width: element.offsetWidth / scale,
			height: element.offsetHeight / scale
		});
	}
	return {
		origin: origin ?? { x: 0, y: 0 },
		rects,
		width: stage.offsetWidth,
		height: stage.offsetHeight
	};
}

export function combineBoxes(
	measurement: StageMeasurement,
	rotationOf: (id: NodeId) => number | undefined
): ReadonlyMap<NodeId, Box> {
	const boxes = new Map<NodeId, Box>();
	for (const [id, rect] of measurement.rects) {
		const rotation = rotationOf(id);
		if (rotation !== undefined) boxes.set(id, { ...rect, rotation });
	}
	return boxes;
}
