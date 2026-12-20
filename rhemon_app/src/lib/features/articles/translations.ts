// SPDX-License-Identifier: AGPL-3.0-only

import { isRecord, type ApiFetch } from '#lib/api/client.ts';
import {
	loadResource,
	readArticleVersion,
	readEntries,
	readString,
	type ArticleLoad,
	type ArticleVersion
} from './api.ts';

export type { ArticleVersion } from './api.ts';

export interface ArticleTranslations {
	groupId: string | null;
	versions: ArticleVersion[];
}

export function loadArticleTranslations(
	fetch: ApiFetch,
	article: string,
	cache?: RequestCache
): Promise<ArticleLoad<ArticleTranslations>> {
	return loadResource(
		fetch,
		`/api/v1/articles/${encodeURIComponent(article)}/translations`,
		readArticleTranslations,
		cache
	);
}

export function readArticleTranslations(body: unknown): ArticleTranslations | null {
	if (!isRecord(body)) return null;
	const groupId = readString(body.group_id);
	const versions = readEntries(body.translations, readArticleVersion);
	if (versions === null || (groupId === null && body.group_id !== null)) return null;
	return { groupId, versions };
}
