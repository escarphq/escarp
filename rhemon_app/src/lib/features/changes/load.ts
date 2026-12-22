// SPDX-License-Identifier: AGPL-3.0-only

import { error, redirect } from '@sveltejs/kit';
import type { ApiFetch } from '#lib/api/client.ts';
import { loadChangePage, type ChangePage, type ChangeScope } from './api.ts';
import {
	appendSearch,
	CHANGES_PAGE_SIZE,
	isCanonicalChangeQuery,
	readChangeQuery,
	type ChangeQuery
} from './query.ts';

export interface ChangesPageData {
	query: ChangeQuery;
	changes: ChangePage | null;
}

interface ChangesRequest {
	fetch: ApiFetch;
	url: URL;
	scope: ChangeScope;
	basePath: string;
}

const REDIRECT_STATUS = 307;

export async function loadChanges({
	fetch,
	url,
	scope,
	basePath
}: ChangesRequest): Promise<ChangesPageData> {
	const parsed = readChangeQuery(url.searchParams);
	const query = scope.kind === 'all' ? parsed : { ...parsed, bots: null };
	if (!isCanonicalChangeQuery(url.searchParams, query)) {
		redirect(REDIRECT_STATUS, appendSearch(basePath, query));
	}

	const outcome = await loadChangePage(fetch, scope, query, CHANGES_PAGE_SIZE);
	if (outcome.ok) return { query, changes: outcome.value };

	const { failure } = outcome;
	if (failure.kind === 'error' && failure.code === 'invalid_cursor' && query.cursor !== null) {
		redirect(REDIRECT_STATUS, appendSearch(basePath, { ...query, cursor: null }));
	}
	if (failure.kind === 'error' && failure.status === 404) error(404, 'Changes not found');
	return { query, changes: null };
}
