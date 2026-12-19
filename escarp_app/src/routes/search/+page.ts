// SPDX-License-Identifier: AGPL-3.0-only

import { error } from '@sveltejs/kit';
import { browser } from '$app/env';
import { isSearchOutage, searchArticles } from '#lib/features/search/api.ts';
import { readSearchLocation } from '#lib/features/search/links.ts';
import type { PageLoadEvent } from './$types';

export async function load({ url, fetch, setHeaders }: PageLoadEvent) {
	const { query, cursor } = readSearchLocation(url);
	const search = query === '' ? null : await searchArticles(fetch, { query, cursor });
	setHeaders({ 'cache-control': search?.ok === false ? 'no-store' : 'private, no-cache' });
	if (!browser && search?.ok === false && isSearchOutage(search.failure)) {
		error(503, { message: 'Search unavailable', searchFailure: search.failure });
	}
	return { query, isFirstPage: cursor === null, search };
}
