// SPDX-License-Identifier: AGPL-3.0-only

import { redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import { loadArticle, requireLoaded } from '#lib/features/articles/api.ts';
import { resolveDocumentMedia } from '#lib/features/media/document-media.ts';
import type { PageLoadEvent } from './$types';

export async function load({ params, url, fetch }: PageLoadEvent) {
	const article = requireLoaded(await loadArticle(fetch, params.slug));
	if (article.slug !== params.slug) {
		redirect(308, new URL(resolve('/articles/[slug]', { slug: article.slug }), url).pathname);
	}
	return { article, media: await resolveDocumentMedia(fetch, article.document) };
}
