// SPDX-License-Identifier: AGPL-3.0-only

import {
	createArticleReference,
	resolveLanguageVersionsPath
} from '#lib/features/articles/address.ts';
import { loadArticleHead, requireLoaded } from '#lib/features/articles/api.ts';
import { redirectToCurrentPath } from '#lib/features/articles/redirect-to-current.ts';
import { loadArticleTranslations } from '#lib/features/articles/translations.ts';
import type { PageLoadEvent } from './$types';

export async function load(event: PageLoadEvent) {
	const { params, fetch } = event;
	const reference = createArticleReference(params);
	const [head, translations] = await Promise.all([
		loadArticleHead(fetch, reference),
		loadArticleTranslations(fetch, reference)
	]);
	const article = requireLoaded(head);
	redirectToCurrentPath(event, resolveLanguageVersionsPath(article));
	return { article, translations: requireLoaded(translations) };
}
