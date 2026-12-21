// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it, vi } from 'vitest';
import { searchArticles } from './api.ts';

const ARTICLE = {
	id: '01a28e00-0000-7000-8000-000000000001',
	slug: 'granite',
	language: 'de',
	title: 'Granite',
	updated_at: '2026-12-18T10:00:00Z',
	excerpt: [
		{ text: '… a coarse ', match: false },
		{ text: '<b>granite</b>', match: true }
	]
};

function respondWith(status: number, body: unknown) {
	return vi.fn<typeof fetch>(() => Promise.resolve(Response.json(body, { status })));
}

function search(fetch: typeof globalThis.fetch, cursor: string | null = null) {
	return searchArticles(fetch, { query: 'granite & “ice”', cursor });
}

describe('searchArticles text kind', () => {
	it.each([
		['fiction', 'fiction'],
		['poem', undefined],
		[undefined, undefined]
	])('reads %j of a hit as %j', async (value, expected) => {
		const result = await search(
			respondWith(200, { articles: [{ ...ARTICLE, text_kind: value }], next_cursor: null })
		);

		expect(result.ok && result.page.articles[0].textKind).toBe(expected);
	});
});

describe('searchArticles', () => {
	it('requests a page without credentials and keeps excerpts as plain text', async () => {
		const fetch = respondWith(200, { articles: [ARTICLE], next_cursor: 'next' });

		const result = await search(fetch, 'a+b/c=');

		const [path, request] = fetch.mock.calls[0];
		const url = new URL(path as string, 'https://rhemon.example');
		expect(url.pathname).toBe('/api/v1/search');
		expect(Object.fromEntries(url.searchParams)).toEqual({
			q: 'granite & “ice”',
			limit: '20',
			cursor: 'a+b/c='
		});
		expect(request).toMatchObject({ method: 'GET', credentials: 'omit' });
		expect(result).toEqual({
			ok: true,
			page: {
				articles: [
					{
						id: ARTICLE.id,
						slug: 'granite',
						language: 'de',
						title: 'Granite',
						updatedAt: '2026-12-18T10:00:00Z',
						excerpt: ARTICLE.excerpt
					}
				],
				nextCursor: 'next'
			}
		});
	});

	it('accepts an empty page and articles without an excerpt', async () => {
		expect(await search(respondWith(200, { articles: [], next_cursor: null }))).toEqual({
			ok: true,
			page: { articles: [], nextCursor: null }
		});
		expect(
			await search(respondWith(200, { articles: [{ ...ARTICLE, excerpt: [] }], next_cursor: null }))
		).toMatchObject({ ok: true, page: { articles: [{ excerpt: [] }] } });
	});

	it.each(['und', undefined])('claims no language for %j', async (language) => {
		const fetch = respondWith(200, { articles: [{ ...ARTICLE, language }], next_cursor: null });

		expect(await search(fetch)).toMatchObject({ ok: true, page: { articles: [{ language: '' }] } });
	});

	it.each([
		[400, 'invalid_search', 'invalid-search'],
		[400, 'invalid_cursor', 'invalid-page'],
		[503, 'service_busy', 'busy'],
		[503, 'search_not_configured', 'not-configured'],
		[503, 'search_unavailable', 'unavailable'],
		[404, 'not_found', 'unavailable'],
		[500, 'internal_error', 'unavailable'],
		[504, 'upstream_timeout', 'unavailable']
	])('classifies %i %s as %s', async (status, code, failure) => {
		expect(await search(respondWith(status, { error: { code } }))).toEqual({ ok: false, failure });
	});

	it('reports an unreachable API as unavailable', async () => {
		expect(await search(() => Promise.reject(new TypeError('failed')))).toEqual({
			ok: false,
			failure: 'unavailable'
		});
	});

	it.each([
		null,
		{ articles: [ARTICLE] },
		{ articles: [{ ...ARTICLE, slug: '../login' }], next_cursor: null },
		{ articles: [{ ...ARTICLE, updated_at: undefined }], next_cursor: null },
		{ articles: [{ ...ARTICLE, excerpt: '<b>granite</b>' }], next_cursor: null },
		{ articles: [{ ...ARTICLE, excerpt: [{ text: 'granite' }] }], next_cursor: null }
	])('rejects a malformed response %#', async (body) => {
		expect(await search(respondWith(200, body))).toEqual({ ok: false, failure: 'unavailable' });
	});
});
