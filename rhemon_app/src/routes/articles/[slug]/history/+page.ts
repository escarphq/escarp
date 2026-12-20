// SPDX-License-Identifier: AGPL-3.0-only

import { error, redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import {
	isUuid,
	loadArticle,
	loadLastLanguageChange,
	loadRevisionPage,
	requireLoaded
} from '#lib/features/articles/api.ts';
import type { PageLoadEvent } from './$types';

export async function load({ params, url, fetch }: PageLoadEvent) {
	const cursor = url.searchParams.get('cursor');
	if (cursor !== null && !isUuid(cursor)) error(404, 'Revision history page not found');

	if (isUuid(params.slug)) {
		const { slug } = requireLoaded(await loadArticle(fetch, params.slug));
		const canonical = new URL(resolve('/articles/[slug]/history', { slug }), url);
		redirect(308, `${canonical.pathname}${url.search}`);
	}

	const [revisions, lastLanguageChange] = await Promise.all([
		loadRevisionPage(fetch, params.slug, cursor),
		loadLastLanguageChange(fetch, params.slug)
	]);
	const page = requireLoaded(revisions);
	return {
		slug: params.slug,
		title: page.title,
		currentRevisionId: page.headRevisionId,
		page,
		languageChangedAt: lastLanguageChange?.createdAt ?? null,
		isFirstPage: cursor === null
	};
}
