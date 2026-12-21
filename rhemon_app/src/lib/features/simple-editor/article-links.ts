// SPDX-License-Identifier: AGPL-3.0-only

import { loadCurrentArticle } from '#lib/features/articles/api.ts';
import { describeArticleUrl } from '#lib/features/articles/article-reference.ts';
import { readReferenceInput } from '#lib/features/articles/link-candidates.ts';
import { displayArticleTitle } from '#lib/features/articles/title.ts';
import { searchArticles } from '#lib/features/search/api.ts';

export interface ArticleLink {
	id: string;
	title: string;
	language: string;
	href: string;
}

export type ArticleLinkSearch = { ok: true; links: ArticleLink[] } | { ok: false };

interface FoundArticle {
	id: string;
	title: string;
	language: string;
	slug: string;
}

function describeLink({ id, title, language, slug }: FoundArticle): ArticleLink {
	const href = describeArticleUrl(language, slug);
	return { id, title: displayArticleTitle(title), language, href };
}

export async function findArticleLinks(
	fetch: typeof globalThis.fetch,
	input: string
): Promise<ArticleLinkSearch> {
	const reference = readReferenceInput(input);
	if (reference !== undefined) {
		const article = await loadCurrentArticle(fetch, reference);
		if (article.ok) return { ok: true, links: [describeLink(article.value)] };
		return article.failure === 'not-found' ? { ok: true, links: [] } : { ok: false };
	}
	const search = await searchArticles(fetch, { query: input.trim(), cursor: null });
	if (search.ok) return { ok: true, links: search.page.articles.map(describeLink) };
	return search.failure === 'invalid-search' ? { ok: true, links: [] } : { ok: false };
}
