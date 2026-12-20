// SPDX-License-Identifier: AGPL-3.0-only

import { createArticleReference, resolveArticlePath } from '#lib/features/articles/address.ts';
import { loadArticle, requireLoaded } from '#lib/features/articles/api.ts';
import { loadArticleTranslations } from '#lib/features/articles/translations.ts';
import { redirectToCurrentPath } from '#lib/features/articles/redirect-to-current.ts';
import { resolveDocumentMedia } from '#lib/features/media/document-media.ts';
import type { PageLoadEvent } from './$types';

export async function load(event: PageLoadEvent) {
	const { params, fetch } = event;
	const reference = createArticleReference(params);
	const [articleLoad, translations] = await Promise.all([
		loadArticle(fetch, reference),
		loadArticleTranslations(fetch, reference)
	]);
	const article = requireLoaded(articleLoad);
	redirectToCurrentPath(event, resolveArticlePath(article));
	return {
		article,
		versions: translations.ok ? translations.value.versions : null,
		media: await resolveDocumentMedia(fetch, article.document)
	};
}
