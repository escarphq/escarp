// SPDX-License-Identifier: AGPL-3.0-only

import type { Guide } from '../../session/studio-session.svelte.ts';
import type { Point } from '../geometry.ts';

export type GuideAxis = Guide['axis'];

export const GUIDE_ATTRIBUTE = 'data-guide-id';

export interface GuideDraft {
	id: number | undefined;
	axis: GuideAxis;
	position: number;
	discarding: boolean;
}

export function findGuideAt(
	guides: readonly Guide[],
	target: EventTarget | null
): Guide | undefined {
	if (!(target instanceof Element)) return undefined;
	const id = target.closest(`[${GUIDE_ATTRIBUTE}]`)?.getAttribute(GUIDE_ATTRIBUTE);
	return id ? guides.find((guide) => String(guide.id) === id) : undefined;
}

export function guideAxisForRuler(rulerAxis: GuideAxis): GuideAxis {
	return rulerAxis === 'x' ? 'y' : 'x';
}

export function readGuidePosition(axis: GuideAxis, design: Point): number {
	return Math.round(axis === 'x' ? design.x : design.y);
}

export function isOverRuler(axis: GuideAxis, viewportPoint: Point): boolean {
	return (axis === 'x' ? viewportPoint.x : viewportPoint.y) < 0;
}

export function addGuide(
	guides: readonly Guide[],
	axis: GuideAxis,
	position: number
): readonly Guide[] {
	const id = guides.reduce((highest, guide) => Math.max(highest, guide.id), 0) + 1;
	return [...guides, { id, axis, position }];
}

export function moveGuide(
	guides: readonly Guide[],
	id: number,
	position: number
): readonly Guide[] {
	return guides.map((guide) => (guide.id === id ? { ...guide, position } : guide));
}

export function removeGuide(guides: readonly Guide[], id: number): readonly Guide[] {
	return guides.filter((guide) => guide.id !== id);
}

export function applyGuideDraft(guides: readonly Guide[], draft: GuideDraft): readonly Guide[] {
	if (draft.id === undefined) {
		return draft.discarding ? guides : addGuide(guides, draft.axis, draft.position);
	}
	return draft.discarding
		? removeGuide(guides, draft.id)
		: moveGuide(guides, draft.id, draft.position);
}

export function listRestingGuides(
	guides: readonly Guide[],
	draft: GuideDraft | undefined
): readonly Guide[] {
	return draft?.id === undefined ? guides : guides.filter((guide) => guide.id !== draft.id);
}
