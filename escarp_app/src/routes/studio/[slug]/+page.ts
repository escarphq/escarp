// SPDX-License-Identifier: AGPL-3.0-only

import { error } from '@sveltejs/kit';
import type { PageLoadEvent } from './$types';
import { loadArticleDocument } from '#lib/features/reader/loading.ts';

export const ssr = false;

export async function load({ params }: PageLoadEvent) {
	const article = await loadArticleDocument(params.slug);
	if (!article) error(404, 'Article not found');
	return { slug: params.slug, article };
}
