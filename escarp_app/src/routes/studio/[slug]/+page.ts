// SPDX-License-Identifier: AGPL-3.0-only

import { error } from '@sveltejs/kit';
import type { PageLoadEvent } from './$types';
import { loadArticleDocument } from '#lib/features/reader/loading.ts';

export const ssr = false;

export async function load({ params }: PageLoadEvent) {
	const article = await loadArticleDocument(params.slug);
	if (!article) error(404, 'Article not found');
	const { developmentFixtureArticles } = await import('#lib/fixtures/articles.ts');
	const availableDocuments = developmentFixtureArticles.flatMap((fixture) =>
		fixture.slug === 'granite' || fixture.slug === 'lake-baikal'
			? [{ slug: fixture.slug, title: fixture.title, kind: 'article' as const }]
			: []
	);
	return { slug: params.slug, article, availableDocuments };
}
