// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it, vi } from 'vitest';
import type { ArticleVersion } from './api.ts';
import { findLinkCandidates, listLinkCandidates, readReferenceInput } from './link-candidates.ts';

const UUID = '0193f1a0-0000-7000-8000-000000000003';

const versions: ArticleVersion[] = [
	{ articleId: 'self', language: 'en', slug: 'granite', title: 'Granite' },
	{ articleId: 'fr', language: 'fr', slug: 'granit', title: 'Granit' }
];

function candidate(id: string, language: string) {
	return { id, language, title: id };
}

describe('listLinkCandidates', () => {
	it('keeps only articles in a free language', () => {
		const found = [
			candidate('de', 'de'),
			candidate('self', 'en'),
			candidate('fr', 'fr'),
			candidate('other-en', 'en'),
			candidate('other-fr', 'fr'),
			candidate('none', ''),
			candidate('de-ch', 'de-CH')
		];

		expect(listLinkCandidates(found, versions).map(({ id }) => id)).toEqual(['de', 'de-ch']);
	});

	it('returns nothing for no results', () => {
		expect(listLinkCandidates([], versions)).toEqual([]);
	});
});

describe('readReferenceInput', () => {
	it.each([
		['de:granit', 'de:granit'],
		['/articles/de/granit', 'de:granit'],
		['https://rhemon.org/articles/de/granit', 'de:granit'],
		[UUID, UUID],
		['granite', undefined],
		['granite rock', undefined],
		['  granite  ', undefined]
	])('reads %j as %j', (input, reference) => {
		expect(readReferenceInput(input)).toBe(reference);
	});
});

describe('findLinkCandidates', () => {
	function respond(status: number, body: unknown) {
		return vi.fn<typeof fetch>(() =>
			Promise.resolve(
				new Response(JSON.stringify(body), {
					status,
					headers: { 'content-type': 'application/json' }
				})
			)
		);
	}

	it('searches for a plain title', async () => {
		const fetch = respond(200, {
			articles: [
				{
					id: 'de',
					slug: 'granit',
					language: 'de',
					title: 'Granit',
					updated_at: '2026-12-01T00:00:00Z',
					excerpt: []
				}
			],
			next_cursor: null
		});

		const result = await findLinkCandidates(fetch, ' granit ');

		expect(fetch.mock.calls[0][0]).toBe('/api/v1/search?q=granit&limit=20');
		expect(result).toMatchObject({ ok: true, candidates: [{ id: 'de', language: 'de' }] });
	});

	it('fails when the search is down', async () => {
		expect(await findLinkCandidates(respond(503, {}), 'granit')).toEqual({ ok: false });
	});

	it('loads an addressed article instead of searching', async () => {
		const fetch = respond(404, {});

		expect(await findLinkCandidates(fetch, 'de:granit')).toEqual({ ok: true, candidates: [] });
		expect(fetch.mock.calls[0][0]).toBe('/api/v1/articles/de%3Agranit');
	});
});
