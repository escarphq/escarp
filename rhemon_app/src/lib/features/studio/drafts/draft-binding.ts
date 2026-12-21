// SPDX-License-Identifier: AGPL-3.0-only

import { DEFAULT_TEXT_KIND } from '#lib/features/articles/text-kind.ts';
import type { DraftMetadata, DraftTarget } from '#lib/features/drafts/api.ts';

export function isSameBinding(target: DraftTarget, draft: DraftMetadata): boolean {
	switch (target.kind) {
		case 'new':
			return (
				target.slug === draft.slug &&
				target.language === draft.language &&
				(target.textKind ?? DEFAULT_TEXT_KIND) === (draft.textKind ?? DEFAULT_TEXT_KIND) &&
				target.translationSource?.revisionId === draft.translationSource?.revisionId
			);
		case 'article':
			return target.baseRevisionId === draft.baseRevisionId;
		case 'profile':
			return target.baseRevisionId === draft.baseRevisionId && target.language === draft.language;
	}
}
