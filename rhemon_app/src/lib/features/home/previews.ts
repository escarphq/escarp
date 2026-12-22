// SPDX-License-Identifier: AGPL-3.0-only

import type { ArticleListEntry, ArticleListImage } from '#lib/features/articles/api.ts';

export const PREVIEW_LIMIT = 8;

export interface ArticlePreview {
	article: ArticleListEntry;
	excerpt: string;
	image?: ArticleListImage;
}

export function selectArticlePreviews(articles: readonly ArticleListEntry[]): ArticlePreview[] {
	return articles.slice(0, PREVIEW_LIMIT).map((entry) => {
		const { excerpt = '', image } = entry.preview ?? {};
		const article = omitPreview(entry);
		return image ? { article, excerpt, image } : { article, excerpt };
	});
}

export function omitPreview(entry: ArticleListEntry): ArticleListEntry {
	const withoutPreview = { ...entry };
	delete withoutPreview.preview;
	return withoutPreview;
}
