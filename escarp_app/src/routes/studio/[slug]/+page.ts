// SPDX-License-Identifier: AGPL-3.0-only

import { error, redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import { loadArticle, requireLoaded } from '#lib/features/articles/api.ts';
import type { PageLoadEvent } from './$types';

export const ssr = false;

export async function load({ params, fetch }: PageLoadEvent) {
	if (!import.meta.env.DEV) error(404, 'Not found');
	const article = requireLoaded(await loadArticle(fetch, params.slug));
	if (article.slug !== params.slug) {
		redirect(308, resolve('/studio/[slug]', { slug: article.slug }));
	}
	return { article };
}
