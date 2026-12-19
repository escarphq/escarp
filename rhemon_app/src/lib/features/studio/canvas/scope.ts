// SPDX-License-Identifier: AGPL-3.0-only

import type { NodeId } from '#lib/features/documents/types.ts';
import type { Point, Rect } from './geometry.ts';

export interface ScopeTransform {
	origin: Point;
	unit: number;
}

export function toScopeBox(rect: Rect, { origin, unit }: ScopeTransform): Rect {
	return {
		x: (rect.x - origin.x) / unit,
		y: (rect.y - origin.y) / unit,
		width: rect.width / unit,
		height: rect.height / unit
	};
}

export function findCommonContainer(
	ids: readonly NodeId[],
	containers: ReadonlyMap<NodeId, NodeId>
): NodeId | undefined {
	const [first, ...rest] = ids.map((id) => containers.get(id));
	if (first === undefined) return undefined;
	return rest.every((container) => container === first) ? first : undefined;
}

export function toScopeBoxes(
	rects: ReadonlyMap<NodeId, Rect>,
	transform: ScopeTransform
): Map<NodeId, Rect> {
	return new Map([...rects].map(([id, rect]) => [id, toScopeBox(rect, transform)]));
}

export function listScopeMembers(
	containers: ReadonlyMap<NodeId, NodeId>,
	scope: NodeId
): Set<NodeId> {
	return new Set([...containers].filter(([, container]) => container === scope).map(([id]) => id));
}

export function pickBoxes<Box>(
	boxes: ReadonlyMap<NodeId, Box>,
	ids: ReadonlySet<NodeId>
): Map<NodeId, Box> {
	return new Map([...boxes].filter(([id]) => ids.has(id)));
}
