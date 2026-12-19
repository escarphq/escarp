// SPDX-License-Identifier: AGPL-3.0-only

import { searchArticles } from '#lib/features/search/api.ts';
import type { PageLoadEvent } from './$types';

export async function load({ url, fetch }: PageLoadEvent) {
	const query = url.searchParams.get('q')?.trim() ?? '';
	const cursor = url.searchParams.get('cursor');
	return {
		query,
		isFirstPage: cursor === null,
		search: query === '' ? null : await searchArticles(fetch, { query, cursor })
	};
}
