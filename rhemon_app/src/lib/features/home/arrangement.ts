// SPDX-License-Identifier: AGPL-3.0-only

import type { ArticleListEntry } from '#lib/features/articles/api.ts';
import type { ArticlePreview } from './previews.ts';

export const PREVIEW_GRID_COLUMNS = 3;
export const FURTHER_ARTICLES_LIMIT = 18;

export interface PreviewArrangement {
	lead: ArticlePreview | undefined;
	illustrated: ArticlePreview[];
	plain: ArticlePreview[];
}

export interface LanguageGroup {
	language: string;
	articles: ArticleListEntry[];
}

export function arrangePreviews(
	previews: readonly ArticlePreview[],
	columns = PREVIEW_GRID_COLUMNS
): PreviewArrangement {
	const leadIndex = Math.max(
		previews.findIndex((preview) => preview.image !== undefined),
		0
	);
	const further = previews.filter((_, index) => index !== leadIndex);
	const withImage = further.filter((preview) => preview.image !== undefined);
	const gridSize =
		withImage.length < columns ? withImage.length : withImage.length - (withImage.length % columns);
	const illustrated = withImage.slice(0, gridSize);
	return {
		lead: previews.at(leadIndex),
		illustrated,
		plain: further.filter((preview) => !illustrated.includes(preview))
	};
}

export function sharesLanguage(language: string, locale: string): boolean {
	return language.split('-')[0] === locale.split('-')[0];
}

export function groupFurtherArticles(
	articles: readonly ArticleListEntry[],
	shownArticles: ReadonlySet<string>,
	locale: string,
	limit = FURTHER_ARTICLES_LIMIT
): LanguageGroup[] {
	const groups = new Map<string, ArticleListEntry[]>();
	const further = articles.filter(({ id }) => !shownArticles.has(id)).slice(0, limit);
	for (const article of further) {
		const group = groups.get(article.language);
		if (group) group.push(article);
		else groups.set(article.language, [article]);
	}
	const ordered = [...groups].map(([language, entries]) => ({ language, articles: entries }));
	return [
		...ordered.filter(({ language }) => sharesLanguage(language, locale)),
		...ordered.filter(({ language }) => !sharesLanguage(language, locale))
	];
}
