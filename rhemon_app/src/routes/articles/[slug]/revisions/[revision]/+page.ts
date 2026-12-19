// SPDX-License-Identifier: AGPL-3.0-only

import { error, redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import {
	isUuid,
	loadArticleHead,
	loadArticleRevision,
	requireLoaded
} from '#lib/features/articles/api.ts';
import { resolveDocumentMedia } from '#lib/features/media/document-media.ts';
import type { PageLoadEvent } from './$types';

export async function load({ params, url, fetch }: PageLoadEvent) {
	if (!isUuid(params.revision)) error(404, 'Revision not found');

	const [revision, head] = await Promise.all([
		loadArticleRevision(fetch, params.slug, params.revision),
		loadArticleHead(fetch, params.slug)
	]);
	const article = requireLoaded(revision);
	if (article.slug !== params.slug || article.revision.id !== params.revision) {
		const canonical = resolve('/articles/[slug]/revisions/[revision]', {
			slug: article.slug,
			revision: article.revision.id
		});
		redirect(308, new URL(canonical, url).pathname);
	}
	return {
		article,
		media: await resolveDocumentMedia(fetch, article.document),
		isCurrent: requireLoaded(head).headRevisionId === article.revision.id
	};
}
