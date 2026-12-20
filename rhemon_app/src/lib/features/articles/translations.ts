// SPDX-License-Identifier: AGPL-3.0-only

import { isRecord, type ApiFetch } from '#lib/api/client.ts';
import { readContentLanguage } from '#lib/features/documents/content-language.ts';
import {
	loadResource,
	readEntries,
	readSlug,
	readString,
	type ArticleHeading,
	type ArticleLoad
} from './api.ts';

export interface ArticleVersion extends ArticleHeading {
	articleId: string;
}

export interface ArticleTranslations {
	groupId: string | null;
	versions: ArticleVersion[];
}

export function loadArticleTranslations(
	fetch: ApiFetch,
	article: string
): Promise<ArticleLoad<ArticleTranslations>> {
	return loadResource(
		fetch,
		`/api/v1/articles/${encodeURIComponent(article)}/translations`,
		readArticleTranslations
	);
}

export function readArticleTranslations(body: unknown): ArticleTranslations | null {
	if (!isRecord(body)) return null;
	const groupId = readString(body.group_id);
	const versions = readEntries(body.translations, readArticleVersion);
	if (versions === null || (groupId === null && body.group_id !== null)) return null;
	return { groupId, versions };
}

export function readArticleVersion(value: unknown): ArticleVersion | null {
	if (!isRecord(value)) return null;
	const articleId = readString(value.article_id);
	const slug = readSlug(value.slug);
	const title = readString(value.title);
	if (articleId === null || slug === null || title === null) return null;
	return { articleId, language: readContentLanguage(value.language), slug, title };
}
