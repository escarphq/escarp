// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it, vi } from 'vitest';
import type { ApiFetch } from '#lib/api/client.ts';
import {
	loadAddressChangePage,
	loadArticleHead,
	loadArticleList,
	loadArticleRevision,
	loadCurrentArticle,
	loadLastAddressChange,
	loadRandomArticle,
	loadRevisionPage
} from './api.ts';

const ARTICLE_ID = '0193f1a0-0000-7000-8000-000000000001';
const REVISION_ID = '0193f1a0-0000-7000-8000-000000000002';

const revision = {
	id: REVISION_ID,
	parent_id: null,
	author: { id: '0193f1a0-0000-7000-8000-000000000003', username: 'editor' },
	summary: 'Create the article',
	created_at: '2026-12-18T10:00:00Z'
};

function respondWith(status: number, body: unknown) {
	return vi.fn<ApiFetch>(() =>
		Promise.resolve(
			new Response(JSON.stringify(body), {
				status,
				headers: { 'content-type': 'application/json' }
			})
		)
	);
}

describe('loadArticleList', () => {
	it('reads a page of articles without credentials', async () => {
		const fetch = respondWith(200, {
			articles: [
				{
					id: ARTICLE_ID,
					slug: 'granite',
					language: 'de',
					title: 'Granite',
					created_at: '2026-12-18T10:00:00Z',
					updated_at: '2026-12-18T10:00:00Z',
					revision
				}
			],
			next_cursor: 'opaque'
		});

		const result = await loadArticleList(fetch, { cursor: 'previous', limit: 10 });

		expect(fetch).toHaveBeenCalledWith(
			'/api/v1/articles?limit=10&cursor=previous',
			expect.objectContaining({ credentials: 'omit' })
		);
		expect(result).toEqual({
			ok: true,
			value: {
				articles: [
					{
						id: ARTICLE_ID,
						slug: 'granite',
						language: 'de',
						title: 'Granite',
						createdAt: '2026-12-18T10:00:00Z',
						updatedAt: '2026-12-18T10:00:00Z',
						revision: {
							id: REVISION_ID,
							parentId: null,
							author: revision.author,
							summary: 'Create the article',
							createdAt: '2026-12-18T10:00:00Z'
						}
					}
				],
				nextCursor: 'opaque'
			}
		});
	});

	it('treats a rejected cursor as a missing page', async () => {
		const result = await loadArticleList(respondWith(400, { error: { code: 'invalid_cursor' } }), {
			cursor: 'stale',
			limit: 10
		});

		expect(result).toEqual({ ok: false, failure: 'not-found' });
	});

	it('keeps entries whose author cannot be resolved', async () => {
		const entry = {
			id: ARTICLE_ID,
			slug: 'granite',
			title: 'Granite',
			created_at: '2026-12-18T10:00:00Z',
			updated_at: '2026-12-18T10:00:00Z'
		};
		const fetch = respondWith(200, {
			articles: [
				{ ...entry, revision: { ...revision, author: null } },
				{ ...entry, revision: { ...revision, author: { id: revision.author.id, username: ' ' } } }
			],
			next_cursor: null
		});

		const result = await loadArticleList(fetch, { cursor: null, limit: 10 });

		expect(result.ok && result.value.articles.map((article) => article.revision.author)).toEqual([
			null,
			null
		]);
	});

	it('rejects entries with slugs that are not article slugs', async () => {
		const fetch = respondWith(200, {
			articles: [{ id: ARTICLE_ID, slug: '../settings', title: 'Granite', revision }],
			next_cursor: null
		});

		expect(await loadArticleList(fetch, { cursor: null, limit: 10 })).toEqual({
			ok: false,
			failure: 'unavailable'
		});
	});
});

describe('article language', () => {
	const document = { schema: 1, root: ARTICLE_ID, nodes: {}, sources: {} };
	const article = { id: ARTICLE_ID, slug: 'granite', title: 'Granite', revision, document };
	const history = {
		head_revision_id: REVISION_ID,
		slug: 'granite',
		title: 'Granite',
		revisions: [revision],
		next_cursor: null
	};

	it.each([
		['de-AT', 'de-AT'],
		['und', ''],
		[undefined, '']
	])('reads %j as %j', async (language, expected) => {
		const articleFetch = respondWith(200, { ...article, language });
		const loads = await Promise.all([
			loadCurrentArticle(articleFetch, 'granite'),
			loadArticleRevision(articleFetch, 'granite', REVISION_ID),
			loadRevisionPage(respondWith(200, { ...history, language }), 'granite', null)
		]);

		expect(loads.map((load) => load.ok && load.value.language)).toEqual([
			expected,
			expected,
			expected
		]);
	});
});

describe('loadRandomArticle', () => {
	it('reads the chosen article', async () => {
		const fetch = respondWith(200, {
			article: { id: ARTICLE_ID, slug: 'lake-baikal', language: 'de' }
		});

		expect(await loadRandomArticle(fetch)).toEqual({
			ok: true,
			value: { id: ARTICLE_ID, slug: 'lake-baikal', language: 'de' }
		});
	});

	it('reports when no article exists', async () => {
		const fetch = respondWith(404, { error: { code: 'not_found' } });

		expect(await loadRandomArticle(fetch)).toEqual({ ok: false, failure: 'not-found' });
	});

	it('reports an unreachable api as unavailable', async () => {
		const fetch = vi.fn<ApiFetch>(() => Promise.reject(new TypeError('fetch failed')));

		expect(await loadRandomArticle(fetch)).toEqual({ ok: false, failure: 'unavailable' });
	});
});

describe('loadCurrentArticle', () => {
	it('revalidates cached responses, so a new revision is never missed', async () => {
		const document = { schema: 1, root: ARTICLE_ID, nodes: {}, sources: {} };
		const fetch = respondWith(200, {
			id: ARTICLE_ID,
			slug: 'granite',
			title: 'Granite',
			revision,
			document
		});

		const result = await loadCurrentArticle(fetch, 'granite');

		expect(result).toMatchObject({ ok: true, value: { revision: { id: REVISION_ID } } });
		expect(fetch).toHaveBeenCalledWith(
			'/api/v1/articles/granite',
			expect.objectContaining({ cache: 'no-cache', credentials: 'omit' })
		);
	});
});

describe('loadArticleHead', () => {
	it('reads the current revision and title from the first revision page', async () => {
		const fetch = respondWith(200, {
			head_revision_id: REVISION_ID,
			slug: 'granite',
			language: 'de',
			title: 'Granite',
			revisions: [revision],
			next_cursor: null
		});

		const result = await loadArticleHead(fetch, 'granite');

		expect(fetch).toHaveBeenCalledWith(
			'/api/v1/articles/granite/revisions?limit=1',
			expect.anything()
		);
		expect(result).toEqual({
			ok: true,
			value: { headRevisionId: REVISION_ID, slug: 'granite', language: 'de', title: 'Granite' }
		});
	});

	it('rejects revision pages without the current revision', async () => {
		const fetch = respondWith(200, { revisions: [revision], next_cursor: null });

		expect(await loadArticleHead(fetch, 'granite')).toEqual({
			ok: false,
			failure: 'unavailable'
		});
	});
});

describe('language and address changes', () => {
	const change = {
		id: REVISION_ID,
		previous_language: 'und',
		previous_slug: 'granite',
		language: 'tw',
		slug: 'granit',
		reason: 'Use the local name',
		changed_by: revision.author,
		created_at: '2026-12-18T10:00:00Z'
	};
	const addressChange = {
		id: REVISION_ID,
		previousLanguage: '',
		language: 'tw',
		previousSlug: 'granite',
		slug: 'granit',
		reason: 'Use the local name',
		changedBy: revision.author,
		createdAt: '2026-12-18T10:00:00Z'
	};

	it('reads a page of changes without credentials', async () => {
		const fetch = respondWith(200, { changes: [change], next_cursor: REVISION_ID });

		const result = await loadAddressChangePage(fetch, 'granite', ARTICLE_ID);

		expect(fetch).toHaveBeenCalledWith(
			`/api/v1/articles/granite/language-address-changes?limit=25&cursor=${ARTICLE_ID}`,
			expect.objectContaining({ credentials: 'omit' })
		);
		expect(result).toEqual({
			ok: true,
			value: { changes: [addressChange], nextCursor: REVISION_ID }
		});
	});

	it('reads changes from before addresses had a language', async () => {
		const earlier = { ...change, previous_slug: null, slug: null, reason: null };

		expect(
			await loadAddressChangePage(
				respondWith(200, { changes: [earlier], next_cursor: null }),
				'granite',
				null
			)
		).toEqual({
			ok: true,
			value: {
				changes: [{ ...addressChange, previousSlug: null, slug: null, reason: null }],
				nextCursor: null
			}
		});
	});

	it('skips kinds of changes it does not know', async () => {
		const unknown = { id: ARTICLE_ID, kind: 'unknown', created_at: change.created_at };
		const changes = [unknown, { ...change, kind: 'address' }];

		expect(
			await loadAddressChangePage(
				respondWith(200, { changes, next_cursor: REVISION_ID }),
				'granite',
				null
			)
		).toEqual({ ok: true, value: { changes: [addressChange], nextCursor: REVISION_ID } });
	});

	it('requests only the last change for the revision history', async () => {
		const fetch = respondWith(200, { changes: [change], next_cursor: null });

		expect(await loadLastAddressChange(fetch, 'granite')).toEqual(addressChange);
		expect(fetch).toHaveBeenCalledWith(
			'/api/v1/articles/granite/language-address-changes?limit=1',
			expect.anything()
		);
	});

	it.each([
		[200, { changes: [], next_cursor: null }],
		[503, { error: { code: 'service_busy', message: '' } }]
	])('reports no last change for a response with status %i', async (status, body) => {
		expect(await loadLastAddressChange(respondWith(status, body), 'granite')).toBeNull();
	});
});
