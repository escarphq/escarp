// SPDX-License-Identifier: AGPL-3.0-only

import { error } from '@sveltejs/kit';
import { createArticleReference, resolveRevisionPath } from '#lib/features/articles/address.ts';
import {
	isUuid,
	loadArticleHead,
	loadArticleRevision,
	requireLoaded
} from '#lib/features/articles/api.ts';
import { redirectToCurrentPath } from '#lib/features/articles/redirect-to-current.ts';
import { renderDocumentFormulas } from '#lib/features/formulas/document-formulas.ts';
import { resolveDocumentMedia } from '#lib/features/media/document-media.ts';
import type { PageLoadEvent } from './$types';

export async function load(event: PageLoadEvent) {
	const { params, fetch } = event;
	if (!isUuid(params.revision)) error(404, 'Revision not found');

	const reference = createArticleReference(params);
	const [revision, head] = await Promise.all([
		loadArticleRevision(fetch, reference, params.revision),
		loadArticleHead(fetch, reference)
	]);
	const article = requireLoaded(revision);
	redirectToCurrentPath(event, resolveRevisionPath(article, article.revision.id));
	const [media, formulas] = await Promise.all([
		resolveDocumentMedia(fetch, article.document),
		renderDocumentFormulas(article.document, `article:${article.id}`)
	]);
	return {
		article,
		media,
		formulas,
		headRevisionId: requireLoaded(head).headRevisionId
	};
}
