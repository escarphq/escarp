// SPDX-License-Identifier: AGPL-3.0-only

import {
	getApiJson,
	interpretResult,
	isRecord,
	type ApiFailure,
	type ApiOutcome,
	type ApiPath,
	type ApiResult
} from '#lib/api/client.ts';
import { readTimestamp } from '#lib/api/timestamps.ts';
import { sendAccountChange } from '#lib/features/account-settings/api.ts';
import { describeSettingsFailure, isFailureCode } from '#lib/features/account-settings/failures.ts';
import { readChangeArticle, type ChangeArticle } from '#lib/features/changes/api.ts';
import { readCursorPage, type CursorPage } from '#lib/features/console/cursor-list.svelte.ts';
import { m } from '#lib/paraglide/messages.js';

export interface WatchedArticle {
	id: string;
	article: ChangeArticle;
	watchedAt: string;
	lastChangedAt: string;
}

const WATCHLIST_PATH: ApiPath = '/api/v1/account/watchlist';
const WATCHLIST_PAGE_SIZE = 50;

function resolveEntryPath(article: string): ApiPath {
	return `${WATCHLIST_PATH}/${encodeURIComponent(article)}`;
}

export function readWatching(body: unknown): boolean | null {
	return isRecord(body) && typeof body.watching === 'boolean' ? body.watching : null;
}

export function readWatchedArticle(value: unknown): WatchedArticle | null {
	if (!isRecord(value)) return null;
	const article = readChangeArticle(value.article);
	const watchedAt = readTimestamp(value.watched_at);
	const lastChangedAt = readTimestamp(value.last_changed_at);
	if (article === null || watchedAt === null || lastChangedAt === null) return null;
	return { id: article.id, article, watchedAt, lastChangedAt };
}

export async function loadWatching(
	article: string,
	signal: AbortSignal
): Promise<ApiOutcome<boolean>> {
	return interpretResult(await getApiJson(resolveEntryPath(article), signal), readWatching);
}

export function watchArticle(article: string): Promise<ApiResult> {
	return sendAccountChange('PUT', resolveEntryPath(article));
}

export function unwatchArticle(article: string): Promise<ApiResult> {
	return sendAccountChange('DELETE', resolveEntryPath(article));
}

export async function loadWatchlist(
	cursor: string | null
): Promise<ApiOutcome<CursorPage<WatchedArticle>>> {
	const query = new URLSearchParams({ limit: String(WATCHLIST_PAGE_SIZE) });
	if (cursor !== null) query.set('cursor', cursor);
	return interpretResult(await getApiJson(`${WATCHLIST_PATH}?${query.toString()}`), (body) =>
		readCursorPage(body, 'articles', readWatchedArticle)
	);
}

export function isWatchlistFull(failure: ApiFailure): boolean {
	return isFailureCode(failure, 'watchlist_full');
}

export function describeWatchlistFailure(failure: ApiFailure): string {
	return isWatchlistFull(failure) ? m.watchlist_full() : describeSettingsFailure(failure);
}
