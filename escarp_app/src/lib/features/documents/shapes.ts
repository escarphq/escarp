// SPDX-License-Identifier: AGPL-3.0-only

import type { ShapeKind } from './types.ts';

const SHAPE_KINDS: ReadonlySet<string> = new Set<ShapeKind>(['rectangle', 'ellipse']);
const FILL_PATTERN = /^#(?:[0-9a-f]{6}|[0-9a-f]{8})$/i;

export function isShapeKind(shape: unknown): shape is ShapeKind {
	return typeof shape === 'string' && SHAPE_KINDS.has(shape);
}

export function resolveShapeFill(fill: unknown): string | undefined {
	return typeof fill === 'string' && FILL_PATTERN.test(fill) ? fill : undefined;
}
