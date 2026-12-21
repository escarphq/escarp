// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFetch } from '#lib/api/client.ts';
import { loadCurrentArticle } from '#lib/features/articles/api.ts';
import { readArticleReference } from '#lib/features/articles/article-reference.ts';
import {
	findLinkCandidates,
	type LinkCandidateLoad
} from '#lib/features/articles/link-candidates.ts';

export async function findArticles(fetch: ApiFetch, input: string): Promise<LinkCandidateLoad> {
	const found = await findLinkCandidates(fetch, input);
	if (found.ok) return found;
	const reference = readArticleReference(input);
	if (reference === undefined) return found;
	const article = await loadCurrentArticle(fetch, reference);
	return article.ok ? { ok: true, candidates: [article.value] } : found;
}
