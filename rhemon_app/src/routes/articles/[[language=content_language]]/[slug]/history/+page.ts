// SPDX-License-Identifier: AGPL-3.0-only

import { error } from '@sveltejs/kit';
import { createArticleReference, resolveHistoryPath } from '#lib/features/articles/address.ts';
import {
	isUuid,
	loadLastAddressChange,
	loadRevisionPage,
	requireLoaded
} from '#lib/features/articles/api.ts';
import { redirectToCurrentPath } from '#lib/features/articles/redirect-to-current.ts';
import { loadSelectedVersions } from '#lib/features/comparison/selection.ts';
import type { PageLoadEvent } from './$types';

export async function load(event: PageLoadEvent) {
	const { params, url, fetch } = event;
	const cursor = url.searchParams.get('cursor');
	if (cursor !== null && !isUuid(cursor)) error(404, 'Revision history page not found');

	const reference = createArticleReference(params);
	const [revisions, lastAddressChange] = await Promise.all([
		loadRevisionPage(fetch, reference, cursor),
		loadLastAddressChange(fetch, reference)
	]);
	const page = requireLoaded(revisions);
	redirectToCurrentPath(event, resolveHistoryPath(page), url.search);
	return {
		page,
		addressChangedAt: lastAddressChange?.createdAt ?? null,
		isFirstPage: cursor === null,
		selected: await loadSelectedVersions(fetch, reference, url.searchParams, page)
	};
}
