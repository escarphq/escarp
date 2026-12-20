// SPDX-License-Identifier: AGPL-3.0-only

import { interpretResult, sendApiJson, type ApiFailure, type ApiPath } from '#lib/api/client.ts';
import { CSRF_TOKEN_HEADER } from '#lib/features/auth/api.ts';
import { readArticleTranslations, type ArticleTranslations } from './translations.ts';

export type TranslationLinkResult =
	{ ok: true; translations: ArticleTranslations } | { ok: false; failure: ApiFailure };

export type TranslationUnlinkResult = { ok: true } | { ok: false; failure: ApiFailure };

const REQUEST_TIMEOUT_MS = 30_000;

function describeGroupPath(article: string): ApiPath {
	return `/api/v1/articles/${encodeURIComponent(article)}/translation-group`;
}

export async function linkArticleVersion(
	csrfToken: string,
	article: string,
	otherArticleId: string
): Promise<TranslationLinkResult> {
	const result = await sendApiJson(
		'PUT',
		describeGroupPath(article),
		{ article_id: otherArticleId },
		{ [CSRF_TOKEN_HEADER]: csrfToken },
		AbortSignal.timeout(REQUEST_TIMEOUT_MS)
	);
	const outcome = interpretResult(result, readArticleTranslations);
	return outcome.ok ? { ok: true, translations: outcome.value } : outcome;
}

export async function unlinkArticleVersion(
	csrfToken: string,
	article: string,
	groupId: string
): Promise<TranslationUnlinkResult> {
	const result = await sendApiJson(
		'DELETE',
		`${describeGroupPath(article)}?group_id=${encodeURIComponent(groupId)}`,
		undefined,
		{ [CSRF_TOKEN_HEADER]: csrfToken },
		AbortSignal.timeout(REQUEST_TIMEOUT_MS)
	);
	return result.ok ? { ok: true } : result;
}
