// SPDX-License-Identifier: AGPL-3.0-only

import {
	ARTICLE_LIST_PAGE_SIZE,
	loadArticleList,
	requireLoaded
} from '#lib/features/articles/api.ts';
import type { PageLoadEvent } from './$types';

export async function load({ url, fetch }: PageLoadEvent) {
	const cursor = url.searchParams.get('cursor');
	const page = requireLoaded(
		await loadArticleList(fetch, { cursor, limit: ARTICLE_LIST_PAGE_SIZE })
	);
	return { page, isFirstPage: cursor === null };
}
