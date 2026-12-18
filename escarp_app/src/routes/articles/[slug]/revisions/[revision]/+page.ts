// SPDX-License-Identifier: AGPL-3.0-only

import { error, redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import {
	isRevisionId,
	loadArticle,
	loadArticleRevision,
	requireLoaded
} from '#lib/features/articles/api.ts';
import type { PageLoadEvent } from './$types';

export async function load({ params, url, fetch }: PageLoadEvent) {
	if (!isRevisionId(params.revision)) error(404, 'Revision not found');

	const [revision, current] = await Promise.all([
		loadArticleRevision(fetch, params.slug, params.revision),
		loadArticle(fetch, params.slug)
	]);
	const article = requireLoaded(revision);
	if (article.slug !== params.slug || article.revision.id !== params.revision) {
		const canonical = resolve('/articles/[slug]/revisions/[revision]', {
			slug: article.slug,
			revision: article.revision.id
		});
		redirect(308, new URL(canonical, url).pathname);
	}
	return { article, isCurrent: requireLoaded(current).revision.id === article.revision.id };
}
