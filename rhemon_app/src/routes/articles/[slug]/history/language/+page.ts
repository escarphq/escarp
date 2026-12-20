// SPDX-License-Identifier: AGPL-3.0-only

import { error, redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import {
	isUuid,
	loadArticle,
	loadArticleHead,
	loadLanguageChangePage,
	requireLoaded
} from '#lib/features/articles/api.ts';
import type { PageLoadEvent } from './$types';

export async function load({ params, url, fetch }: PageLoadEvent) {
	const cursor = url.searchParams.get('cursor');
	if (cursor !== null && !isUuid(cursor)) error(404, 'Language history page not found');

	if (isUuid(params.slug)) {
		const { slug } = requireLoaded(await loadArticle(fetch, params.slug));
		const canonical = new URL(resolve('/articles/[slug]/history/language', { slug }), url);
		redirect(308, `${canonical.pathname}${url.search}`);
	}

	const [head, page] = await Promise.all([
		loadArticleHead(fetch, params.slug),
		loadLanguageChangePage(fetch, params.slug, cursor)
	]);
	const { title, language } = requireLoaded(head);
	return {
		slug: params.slug,
		title,
		language,
		page: requireLoaded(page),
		isFirstPage: cursor === null
	};
}
