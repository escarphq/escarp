// SPDX-License-Identifier: AGPL-3.0-only

import { error, redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import { loadRandomArticle } from '#lib/features/articles/api.ts';
import type { PageLoadEvent } from './$types';

export async function load({ url, fetch }: PageLoadEvent) {
	const article = await loadRandomArticle(fetch);
	if (article.ok) {
		const target = resolve('/articles/[slug]', { slug: article.value.slug });
		redirect(307, new URL(target, url).pathname);
	}
	if (article.failure === 'unavailable') error(503, 'Random article temporarily unavailable');
}
