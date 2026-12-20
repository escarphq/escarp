// SPDX-License-Identifier: AGPL-3.0-only

import { redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import { loadCurrentArticle, requireLoaded } from '#lib/features/articles/api.ts';
import type { PageLoadEvent } from './$types';

export async function load({ params, fetch, parent }: PageLoadEvent) {
	await parent();
	const article = requireLoaded(await loadCurrentArticle(fetch, params.article));
	if (article.id !== params.article) {
		redirect(308, resolve('/studio/[article]', { article: article.id }));
	}
	return { article };
}
