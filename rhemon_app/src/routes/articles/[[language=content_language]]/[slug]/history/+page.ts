// SPDX-License-Identifier: AGPL-3.0-only

import { error } from '@sveltejs/kit';
import { createArticleReference, resolveHistoryPath } from '#lib/features/articles/address.ts';
import {
	isUuid,
	loadLastLanguageChange,
	loadRevisionPage,
	requireLoaded
} from '#lib/features/articles/api.ts';
import { redirectToCurrentPath } from '#lib/features/articles/redirect-to-current.ts';
import type { PageLoadEvent } from './$types';

export async function load(event: PageLoadEvent) {
	const { params, url, fetch } = event;
	const cursor = url.searchParams.get('cursor');
	if (cursor !== null && !isUuid(cursor)) error(404, 'Revision history page not found');

	const reference = createArticleReference(params);
	const [revisions, lastLanguageChange] = await Promise.all([
		loadRevisionPage(fetch, reference, cursor),
		loadLastLanguageChange(fetch, reference)
	]);
	const page = requireLoaded(revisions);
	redirectToCurrentPath(event, resolveHistoryPath(page), url.search);
	return {
		page,
		languageChangedAt: lastLanguageChange?.createdAt ?? null,
		isFirstPage: cursor === null
	};
}
