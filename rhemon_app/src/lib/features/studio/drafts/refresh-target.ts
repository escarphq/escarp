// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFetch } from '#lib/api/client.ts';
import {
	loadEditableArticle,
	loadEditableRevision,
	type ArticleLoad
} from '#lib/features/articles/api.ts';
import type { StudioTarget } from './open-document.ts';

export async function refreshTarget(
	fetch: ApiFetch,
	target: StudioTarget
): Promise<ArticleLoad<StudioTarget>> {
	if (target.kind === 'article') {
		const article = await loadEditableArticle(fetch, target.article.id);
		return article.ok ? { ok: true, value: { kind: 'article', article: article.value } } : article;
	}
	if (target.kind === 'new' && target.translation) {
		const { original, language } = target.translation;
		const loaded = await loadEditableRevision(fetch, original.id, original.revision.id, 'no-cache');
		return loaded.ok
			? { ok: true, value: { ...target, translation: { original: loaded.value, language } } }
			: loaded;
	}
	return { ok: true, value: target };
}
