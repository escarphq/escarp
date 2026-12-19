// SPDX-License-Identifier: AGPL-3.0-only

import type { ShapeKind } from './types.ts';

const SHAPE_KINDS: ReadonlySet<string> = new Set<ShapeKind>(['rectangle', 'ellipse']);

export function isShapeKind(shape: unknown): shape is ShapeKind {
	return typeof shape === 'string' && SHAPE_KINDS.has(shape);
}
