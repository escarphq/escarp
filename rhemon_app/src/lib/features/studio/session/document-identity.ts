// SPDX-License-Identifier: AGPL-3.0-only

import type { DraftMetadata, DraftTarget } from '#lib/features/drafts/api.ts';
import { articleKey, draftKey } from '../drafts/local-drafts.ts';

export interface DocumentIdentitySources {
	accountId: string;
	startKey: string;
	target: DraftTarget;
	draft: DraftMetadata | null;
}

export function listDocumentIdentities(sources: DocumentIdentitySources): string[] {
	const { accountId, startKey, target, draft } = sources;
	const keys = new Set([startKey]);
	if (target.kind === 'article') keys.add(articleKey(target.articleId));
	if (draft) keys.add(draftKey(draft.id));
	if (draft?.articleId) keys.add(articleKey(draft.articleId));
	return [...keys].map((key) => `${accountId}/${key}`);
}
