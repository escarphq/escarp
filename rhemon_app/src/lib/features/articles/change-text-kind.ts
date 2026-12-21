// SPDX-License-Identifier: AGPL-3.0-only

import { isRecord, sendApiJson, UNEXPECTED_RESPONSE, type ApiFailure } from '#lib/api/client.ts';
import { CSRF_TOKEN_HEADER } from '#lib/features/auth/api.ts';
import { readTextKind, type TextKind } from './text-kind.ts';

export interface ArticleTextKindChange {
	textKind: TextKind;
	expectedKind: TextKind;
}

export type ArticleTextKindResult =
	{ ok: true; textKind: TextKind } | { ok: false; failure: ApiFailure };

const REQUEST_TIMEOUT_MS = 30_000;

export async function changeArticleTextKind(
	csrfToken: string,
	articleId: string,
	change: ArticleTextKindChange
): Promise<ArticleTextKindResult> {
	const result = await sendApiJson(
		'PUT',
		`/api/v1/articles/${encodeURIComponent(articleId)}/text-kind`,
		{ text_kind: change.textKind, expected_kind: change.expectedKind },
		{ [CSRF_TOKEN_HEADER]: csrfToken },
		AbortSignal.timeout(REQUEST_TIMEOUT_MS)
	);
	if (!result.ok) return result;
	const textKind = isRecord(result.body) ? readTextKind(result.body.text_kind) : undefined;
	return textKind === undefined
		? { ok: false, failure: UNEXPECTED_RESPONSE }
		: { ok: true, textKind };
}
