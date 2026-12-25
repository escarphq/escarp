// SPDX-License-Identifier: AGPL-3.0-only

import { redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import { createArticleReference } from '#lib/features/articles/address.ts';
import { loadEditableArticle, requireLoaded } from '#lib/features/articles/api.ts';
import type { PageLoadEvent } from './$types';

export async function load({ params, fetch, parent }: PageLoadEvent) {
	await parent();
	const reference = createArticleReference({ slug: params.article });
	const article = requireLoaded(await loadEditableArticle(fetch, reference));
	if (article.id !== params.article) {
		redirect(308, resolve('/studio/[article]', { article: article.id }));
	}
	return { article };
}
