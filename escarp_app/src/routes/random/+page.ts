// SPDX-License-Identifier: AGPL-3.0-only

import { redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import { pickRandomArticle } from '#lib/features/articles/catalog.ts';

export async function load() {
	const article = await pickRandomArticle();
	if (article) redirect(307, resolve('/articles/[slug]', { slug: article.slug }));
}
