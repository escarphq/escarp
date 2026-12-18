// SPDX-License-Identifier: AGPL-3.0-only

import { error, redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import {
	isRevisionId,
	loadArticle,
	loadRevisionPage,
	requireLoaded
} from '#lib/features/articles/api.ts';
import type { PageLoadEvent } from './$types';

export async function load({ params, url, fetch }: PageLoadEvent) {
	const cursor = url.searchParams.get('cursor');
	if (cursor !== null && !isRevisionId(cursor)) error(404, 'Revision history page not found');

	const [article, page] = await Promise.all([
		loadArticle(fetch, params.slug),
		loadRevisionPage(fetch, params.slug, cursor)
	]);
	const { slug, title, revision } = requireLoaded(article);
	if (slug !== params.slug) {
		const canonical = new URL(resolve('/articles/[slug]/history', { slug }), url);
		redirect(308, `${canonical.pathname}${url.search}`);
	}
	return {
		slug,
		title,
		currentRevisionId: revision.id,
		page: requireLoaded(page),
		isFirstPage: cursor === null
	};
}
