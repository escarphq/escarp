// SPDX-License-Identifier: AGPL-3.0-only

import { error } from '@sveltejs/kit';
import type { PageLoadEvent } from './$types';
import { findArticle } from '#lib/features/articles/catalog.ts';
import { loadArticleDocument } from '#lib/features/reader/loading.ts';

export async function load({ params }: PageLoadEvent) {
	const [summary, article] = await Promise.all([
		findArticle(params.slug),
		loadArticleDocument(params.slug)
	]);
	if (!summary) error(404, 'Article not found');
	return { summary, article };
}
