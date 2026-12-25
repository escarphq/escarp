// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import { error } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import type { ApiFetch } from '#lib/api/client.ts';
import {
	isUuid,
	loadEditableRevision,
	requireLoaded,
	type PublishedArticle
} from '#lib/features/articles/api.ts';
import { CONTENT_LANGUAGES } from '#lib/features/documents/content-languages.ts';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import type { NewTranslation } from '../drafts/open-document.ts';

const ORIGINAL_PARAMETER = 'translate';
const REVISION_PARAMETER = 'revision';
const LANGUAGE_PARAMETER = 'language';

export function isTranslationLanguage(language: string | null): language is string {
	return language !== null && CONTENT_LANGUAGES.includes(language);
}

export function resolveNewTranslationPath(original: PublishedArticle, language: string): string {
	const query = new URLSearchParams({
		id: generateUuidV7(),
		[ORIGINAL_PARAMETER]: original.id,
		[REVISION_PARAMETER]: original.revision.id,
		[LANGUAGE_PARAMETER]: language
	});
	return `${resolve('/studio/drafts/new')}?${query.toString()}`;
}

export async function loadNewTranslation(
	fetch: ApiFetch,
	query: URLSearchParams
): Promise<NewTranslation | undefined> {
	const article = query.get(ORIGINAL_PARAMETER);
	if (article === null) return undefined;
	const revision = query.get(REVISION_PARAMETER);
	const language = query.get(LANGUAGE_PARAMETER);
	if (!isUuid(article) || revision === null || !isUuid(revision))
		error(404, m.studio_error_article_not_found());
	if (!isTranslationLanguage(language)) error(404, m.studio_error_language_not_found());
	return {
		original: requireLoaded(await loadEditableRevision(fetch, article, revision)),
		language
	};
}
