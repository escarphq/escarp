// SPDX-License-Identifier: AGPL-3.0-only

import { loadArticleList } from '#lib/features/articles/api.ts';
import type { PageLoadEvent } from './$types';

const RECENTLY_UPDATED_LIMIT = 10;

export async function load({ fetch }: PageLoadEvent) {
	return {
		recentlyUpdated: await loadArticleList(fetch, { cursor: null, limit: RECENTLY_UPDATED_LIMIT })
	};
}
