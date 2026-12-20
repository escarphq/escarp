// SPDX-License-Identifier: AGPL-3.0-only

import type { ResolvedLayout } from '#lib/features/documents/layout.ts';
import type { ArticleDocument, NodeId } from '#lib/features/documents/types.ts';
import { findCanvas } from '../core/document-height.ts';

export const PLACEMENT_GAP = 24;

export function findDocumentEnd(
	document: ArticleDocument,
	container: NodeId,
	layout: ResolvedLayout
): number | undefined {
	if (container !== document.root) return undefined;
	const extents = findCanvas(document, container, layout.source)?.extents ?? [];
	if (extents.length === 0) return undefined;
	return Math.ceil(Math.max(...extents.map(({ bottom }) => bottom)));
}

export function transferTop(
	document: ArticleDocument,
	container: NodeId,
	active: ResolvedLayout | undefined,
	top: number
): (layout: ResolvedLayout, proportional: number) => number {
	const end = active && findDocumentEnd(document, container, active);
	const isBelowEverything = end !== undefined && top >= end;
	return (layout, proportional) => {
		if (layout.source === active?.source) return proportional;
		const otherEnd = findDocumentEnd(document, container, layout);
		if (otherEnd === undefined) return proportional;
		const belowEnd = otherEnd + PLACEMENT_GAP;
		return isBelowEverything ? belowEnd : Math.min(proportional, belowEnd);
	};
}
