// SPDX-License-Identifier: AGPL-3.0-only

import { sendApiJson, type ApiFailure } from '#lib/api/client.ts';
import { CSRF_TOKEN_HEADER } from '#lib/features/auth/api.ts';

export interface SlugChange {
	slug: string;
	expectedSlug: string;
	reason: string;
}

export interface ArticleLanguageChange {
	language: string;
	expectedLanguage: string;
	address?: SlugChange;
}

export interface ArticleSlugChange extends SlugChange {
	expectedLanguage: string;
}

export type ArticleAddressResult = { ok: true } | { ok: false; failure: ApiFailure };

const REQUEST_TIMEOUT_MS = 30_000;

export function changeArticleLanguage(
	csrfToken: string,
	articleId: string,
	{ language, expectedLanguage, address }: ArticleLanguageChange
): Promise<ArticleAddressResult> {
	return sendAddressChange(csrfToken, articleId, 'language', {
		language,
		expected_language: expectedLanguage,
		...(address && describeSlugChange(address))
	});
}

export function changeArticleSlug(
	csrfToken: string,
	articleId: string,
	{ expectedLanguage, ...change }: ArticleSlugChange
): Promise<ArticleAddressResult> {
	return sendAddressChange(csrfToken, articleId, 'slug', {
		...describeSlugChange(change),
		expected_language: expectedLanguage
	});
}

function describeSlugChange({ slug, expectedSlug, reason }: SlugChange) {
	return { slug, expected_slug: expectedSlug, reason };
}

async function sendAddressChange(
	csrfToken: string,
	articleId: string,
	property: 'language' | 'slug',
	payload: Record<string, string>
): Promise<ArticleAddressResult> {
	const result = await sendApiJson(
		'PUT',
		`/api/v1/articles/${encodeURIComponent(articleId)}/${property}`,
		payload,
		{ [CSRF_TOKEN_HEADER]: csrfToken },
		AbortSignal.timeout(REQUEST_TIMEOUT_MS)
	);
	return result.ok ? { ok: true } : result;
}
