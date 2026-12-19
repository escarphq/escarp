// SPDX-License-Identifier: AGPL-3.0-only

import { error, redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import {
	isUuid,
	loadArticle,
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

	const page = requireLoaded(await loadRevisionPage(fetch, params.slug, cursor));
	return {
		slug: params.slug,
		title: page.title,
		currentRevisionId: page.headRevisionId,
		page,
		isFirstPage: cursor === null
	};
}
