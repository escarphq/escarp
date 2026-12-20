// SPDX-License-Identifier: AGPL-3.0-only

import { resolve } from '$app/paths';
import { UNDETERMINED_LANGUAGE } from '#lib/features/documents/content-languages.ts';
import { isLanguageSegment } from './language-segment.ts';

const RANDOM_ARTICLE_ENDPOINT = 'random';

export interface ArticleAddress {
	language?: string;
	slug: string;
}

export function createArticleReference(address: ArticleAddress): string {
	const { language, slug } = findLanguage(address);
	if (language) return `${language}:${slug}`;
	return slug === RANDOM_ARTICLE_ENDPOINT ? `${UNDETERMINED_LANGUAGE}:${slug}` : slug;
}

export function resolveArticlePath(address: ArticleAddress) {
	return resolve('/articles/[[language=content_language]]/[slug]', findLanguage(address));
}

export function resolveRevisionPath(address: ArticleAddress, revision: string) {
	return resolve('/articles/[[language=content_language]]/[slug]/revisions/[revision]', {
		...findSubpageLanguage(address),
		revision
	});
}

export function resolveHistoryPath(address: ArticleAddress, cursor?: string) {
	const query = cursor === undefined ? '' : (`?cursor=${encodeURIComponent(cursor)}` as const);
	return resolve(
		`/articles/[[language=content_language]]/[slug]/history${query}`,
		findSubpageLanguage(address)
	);
}

export function resolveLanguageHistoryPath(address: ArticleAddress, cursor?: string) {
	const query = cursor === undefined ? '' : (`?cursor=${encodeURIComponent(cursor)}` as const);
	return resolve(
		`/articles/[[language=content_language]]/[slug]/history/language${query}`,
		findSubpageLanguage(address)
	);
}

export function resolveLanguageVersionsPath(address: ArticleAddress) {
	return resolve(
		'/articles/[[language=content_language]]/[slug]/languages',
		findSubpageLanguage(address)
	);
}

export function resolveTranslationPath(articleId: string, language?: string) {
	const query =
		language === undefined ? '' : (`?language=${encodeURIComponent(language)}` as const);
	return resolve(`/studio/translate/[article]${query}`, { article: articleId });
}

function findLanguage({ language, slug }: ArticleAddress): ArticleAddress {
	return language && language !== UNDETERMINED_LANGUAGE ? { language, slug } : { slug };
}

function findSubpageLanguage(address: ArticleAddress): ArticleAddress {
	const { language, slug } = findLanguage(address);
	if (language) return { language, slug };
	return isLanguageSegment(slug) ? { language: UNDETERMINED_LANGUAGE, slug } : { slug };
}
