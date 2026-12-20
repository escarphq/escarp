// SPDX-License-Identifier: AGPL-3.0-only

import { createArticleReference, resolveArticlePath } from '#lib/features/articles/address.ts';
import { loadArticle, requireLoaded } from '#lib/features/articles/api.ts';
import { redirectToCurrentPath } from '#lib/features/articles/redirect-to-current.ts';
import { resolveDocumentMedia } from '#lib/features/media/document-media.ts';
import type { PageLoadEvent } from './$types';

export async function load(event: PageLoadEvent) {
	const { params, fetch } = event;
	const article = requireLoaded(await loadArticle(fetch, createArticleReference(params)));
	redirectToCurrentPath(event, resolveArticlePath(article));
	return { article, media: await resolveDocumentMedia(fetch, article.document) };
}
