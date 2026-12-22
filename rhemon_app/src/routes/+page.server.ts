// SPDX-License-Identifier: AGPL-3.0-only

import { loadArticleList } from '#lib/features/articles/api.ts';
import { loadChangePage } from '#lib/features/changes/api.ts';
import { NO_FILTER } from '#lib/features/changes/query.ts';
import { omitPreview, selectArticlePreviews } from '#lib/features/home/previews.ts';
import type { PageServerLoadEvent } from './$types';

const ARTICLE_LIST_LIMIT = 30;
const CHANGES_LIMIT = 5;

export async function load({ fetch }: PageServerLoadEvent) {
	const [articles, changes] = await Promise.all([
		loadArticleList(fetch, { cursor: null, limit: ARTICLE_LIST_LIMIT, include: 'preview' }),
		loadChangePage(fetch, { kind: 'all' }, { ...NO_FILTER, cursor: null }, CHANGES_LIMIT)
	]);
	if (!articles.ok) return { articles, changes, previews: [] };
	const entries = articles.value.articles;
	return {
		articles: { ...articles, value: { ...articles.value, articles: entries.map(omitPreview) } },
		changes,
		previews: selectArticlePreviews(entries)
	};
}
