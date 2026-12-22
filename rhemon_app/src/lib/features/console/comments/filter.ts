// SPDX-License-Identifier: AGPL-3.0-only

import { readArticleReference } from '#lib/features/articles/article-reference.ts';
import { m } from '#lib/paraglide/messages.js';

export type ArticleInput = { ok: true; article: string | null } | { ok: false; error: string };

export function readArticleInput(input: string): ArticleInput {
	if (input.trim() === '') return { ok: true, article: null };
	const article = readArticleReference(input);
	return article === undefined
		? { ok: false, error: m.console_comments_article_invalid() }
		: { ok: true, article };
}
