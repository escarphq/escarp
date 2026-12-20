// SPDX-License-Identifier: AGPL-3.0-only

import { sendApiJson, type ApiFailure } from '#lib/api/client.ts';
import { CSRF_TOKEN_HEADER } from '#lib/features/auth/api.ts';

export interface ArticleSlugChange {
	slug: string;
	expectedSlug: string;
	reason: string;
}

export interface ArticleLanguageChange {
	language: string;
	expectedLanguage: string;
	address?: ArticleSlugChange;
}

export type ArticleLanguageResult = { ok: true } | { ok: false; failure: ApiFailure };

const REQUEST_TIMEOUT_MS = 30_000;

export async function changeArticleLanguage(
	csrfToken: string,
	articleId: string,
	{ language, expectedLanguage, address }: ArticleLanguageChange
): Promise<ArticleLanguageResult> {
	const result = await sendApiJson(
		'PUT',
		`/api/v1/articles/${encodeURIComponent(articleId)}/language`,
		{
			language,
			expected_language: expectedLanguage,
			...(address && {
				slug: address.slug,
				expected_slug: address.expectedSlug,
				reason: address.reason
			})
		},
		{ [CSRF_TOKEN_HEADER]: csrfToken },
		AbortSignal.timeout(REQUEST_TIMEOUT_MS)
	);
	return result.ok ? { ok: true } : result;
}
