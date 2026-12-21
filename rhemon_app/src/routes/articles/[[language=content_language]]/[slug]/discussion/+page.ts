// SPDX-License-Identifier: AGPL-3.0-only

import { error } from '@sveltejs/kit';
import { createArticleReference, resolveDiscussionPath } from '#lib/features/articles/address.ts';
import { loadArticleHead, requireLoaded } from '#lib/features/articles/api.ts';
import { redirectToCurrentPath } from '#lib/features/articles/redirect-to-current.ts';
import { loadDiscussionPage } from '#lib/features/discussions/api.ts';
import { isDiscussionCursor } from '#lib/features/discussions/permalink.ts';
import type { PageLoadEvent } from './$types';

export async function load(event: PageLoadEvent) {
	const { params, url, fetch } = event;
	const cursor = url.searchParams.get('cursor');
	if (cursor !== null && !isDiscussionCursor(cursor)) error(404, 'Discussion page not found');

	const reference = createArticleReference(params);
	const [head, discussion] = await Promise.all([
		loadArticleHead(fetch, reference),
		loadDiscussionPage(fetch, reference, cursor)
	]);
	const article = requireLoaded(head);
	redirectToCurrentPath(event, resolveDiscussionPath(article), url.search);
	return {
		article,
		reference,
		discussion: requireLoaded(discussion),
		isFirstPage: cursor === null
	};
}
