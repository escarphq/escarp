// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { ARTICLE_ID, ARTICLE_JSON, createChangeArticle } from '#lib/testing/changes.ts';
import { describeWatchlistFailure, readWatchedArticle, readWatching } from './api.ts';

const ENTRY = {
	article: ARTICLE_JSON,
	watched_at: '2026-12-20T10:00:00Z',
	last_changed_at: '2026-12-21T08:30:00Z'
};

describe('readWatchedArticle', () => {
	it('reads the article and its times', () => {
		expect(readWatchedArticle(ENTRY)).toEqual({
			id: ARTICLE_ID,
			article: expect.objectContaining(createChangeArticle()) as unknown,
			watchedAt: ENTRY.watched_at,
			lastChangedAt: ENTRY.last_changed_at
		});
	});

	it.each([
		null,
		{ ...ENTRY, article: null },
		{ ...ENTRY, watched_at: 'yesterday' },
		{ ...ENTRY, last_changed_at: undefined }
	])('rejects %j', (value) => {
		expect(readWatchedArticle(value)).toBeNull();
	});
});

describe('readWatching', () => {
	it.each([
		[{ watching: true }, true],
		[{ watching: false }, false],
		[{ watching: 'yes' }, null],
		[null, null]
	])('reads %j as %s', (body, expected) => {
		expect(readWatching(body)).toBe(expected);
	});
});

describe('describeWatchlistFailure', () => {
	it('explains a full watchlist and leaves other failures to the general texts', () => {
		const failure = { kind: 'error' as const, status: 409, retryAfterSeconds: null };
		expect(describeWatchlistFailure({ ...failure, code: 'watchlist_full' })).toBe(
			'Your watchlist is full. Remove an article before you add another one.'
		);
		expect(describeWatchlistFailure({ ...failure, status: 401, code: 'unauthenticated' })).toBe(
			'Your session has ended. Sign in again to continue.'
		);
	});
});
