// SPDX-License-Identifier: AGPL-3.0-only

import { loadCurrentArticle, isUuid, type ArticleVersion } from './api.ts';
import { readArticleReference } from './article-reference.ts';
import { searchArticles } from '#lib/features/search/api.ts';

export interface LinkCandidate {
	id: string;
	language: string;
	title: string;
}

export type LinkCandidateLoad = { ok: true; candidates: LinkCandidate[] } | { ok: false };

const REFERENCE_MARKERS = /[/:]/;

export function readReferenceInput(input: string): string | undefined {
	const trimmed = input.trim();
	if (!REFERENCE_MARKERS.test(trimmed) && !isUuid(trimmed)) return undefined;
	return readArticleReference(trimmed);
}

export function listLinkCandidates(
	found: readonly LinkCandidate[],
	versions: readonly ArticleVersion[]
): LinkCandidate[] {
	const takenIds = new Set(versions.map((version) => version.articleId));
	const takenLanguages = new Set(versions.map((version) => version.language));
	return found.filter(
		({ id, language }) => language !== '' && !takenIds.has(id) && !takenLanguages.has(language)
	);
}

export async function findLinkCandidates(
	fetch: typeof globalThis.fetch,
	input: string
): Promise<LinkCandidateLoad> {
	const reference = readReferenceInput(input);
	if (reference !== undefined) return findReferencedArticle(fetch, reference);
	const search = await searchArticles(fetch, { query: input.trim(), cursor: null });
	if (search.ok) return { ok: true, candidates: search.page.articles };
	return search.failure === 'invalid-search' ? { ok: true, candidates: [] } : { ok: false };
}

async function findReferencedArticle(
	fetch: typeof globalThis.fetch,
	reference: string
): Promise<LinkCandidateLoad> {
	const loaded = await loadCurrentArticle(fetch, reference);
	if (loaded.ok) return { ok: true, candidates: [loaded.value] };
	return loaded.failure === 'not-found' ? { ok: true, candidates: [] } : { ok: false };
}
