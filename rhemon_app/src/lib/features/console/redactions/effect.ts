// SPDX-License-Identifier: AGPL-3.0-only

import type { ArticleDryRun, RevisionPreview } from './api.ts';
import { isRevisionSelected, type ArticleTargets } from './request.ts';

export type RevisionEffectKind =
	'removed' | 'keeps-content' | 'still-contains' | 'summary-only' | 'untouched';

export interface RevisionEffect {
	id: string;
	createdAt: string;
	kind: RevisionEffectKind;
	isCurrent: boolean;
	removesSummary: boolean;
	keepsSummary: boolean;
	elementIds: string[];
}

function classifyRevision(
	{ id, treatment, redactsSummary }: RevisionPreview,
	targets: ArticleTargets,
	headRevisionId: string
): RevisionEffectKind {
	switch (treatment) {
		case null:
			return 'untouched';
		case 'remapped':
			return 'keeps-content';
		case 'redacted':
			return isRevisionSelected(targets, id, headRevisionId) ? 'removed' : 'keeps-content';
		case 'unchanged':
			return redactsSummary ? 'summary-only' : 'still-contains';
	}
}

export function describeRevisionEffects(
	effect: ArticleDryRun,
	targets: ArticleTargets
): RevisionEffect[] {
	const headRevisionId = effect.revisions.at(-1)?.id ?? '';
	return effect.revisions
		.map((revision) => ({
			id: revision.id,
			createdAt: revision.createdAt,
			kind: classifyRevision(revision, targets, headRevisionId),
			isCurrent: revision.id === headRevisionId,
			removesSummary: revision.redactsSummary,
			keepsSummary: revision.hasSummary && !revision.redactsSummary,
			elementIds: revision.elements.map((element) => element.id)
		}))
		.reverse();
}

export function hasDifferentWordings(effect: ArticleDryRun): boolean {
	const digests = new Map<string, string>();
	return effect.revisions.some(({ elements }) =>
		elements.some(({ id, digest }) => {
			const known = digests.get(id);
			digests.set(id, digest);
			return known !== undefined && known !== digest;
		})
	);
}
