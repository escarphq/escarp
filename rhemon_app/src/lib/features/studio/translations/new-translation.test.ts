// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it, vi } from 'vitest';
import granite from '#lib/fixtures/documents/granite.json';
import type { PublishedArticle } from '#lib/features/articles/api.ts';
import {
	isTranslationLanguage,
	loadNewTranslation,
	resolveNewTranslationPath
} from './new-translation.ts';

const ARTICLE_ID = '01a28861-2eb4-7eae-969b-b9d355036e99';
const REVISION_ID = '01a28861-2eb4-7eae-969b-b9d355036e98';
const ORIGINAL: PublishedArticle = {
	id: ARTICLE_ID,
	slug: 'granite',
	language: 'en',
	title: 'Granite',
	redactionGeneration: 0,
	translationSource: null,
	revision: {
		id: REVISION_ID,
		parentId: null,
		author: null,
		summary: '',
		createdAt: '2026-12-18T10:00:00Z'
	},
	document: granite
};
const ARTICLE_RESPONSE = {
	id: ARTICLE_ID,
	slug: 'granite',
	language: 'en',
	title: 'Granite',
	revision: {
		id: REVISION_ID,
		parent_id: null,
		author: null,
		summary: '',
		created_at: '2026-12-18T10:00:00Z'
	},
	document: granite
};

function createQuery(parameters: Record<string, string>): URLSearchParams {
	return new URLSearchParams({
		translate: ARTICLE_ID,
		revision: REVISION_ID,
		language: 'de',
		...parameters
	});
}

function mockFetch(response = Response.json(ARTICLE_RESPONSE)) {
	return vi.fn<typeof fetch>(() => Promise.resolve(response.clone()));
}

describe('resolveNewTranslationPath', () => {
	it('describes the original revision and the language in the query', () => {
		const path = resolveNewTranslationPath(ORIGINAL, 'de');
		const [pathname, query] = path.split('?');
		const parameters = new URLSearchParams(query);
		expect(pathname).toBe('/studio/drafts/new');
		expect(parameters.get('translate')).toBe(ARTICLE_ID);
		expect(parameters.get('revision')).toBe(REVISION_ID);
		expect(parameters.get('language')).toBe('de');
		expect(parameters.get('id')).toMatch(/^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-/);
	});

	it('uses a new document id for every translation', () => {
		const ids = [1, 2].map(() =>
			new URLSearchParams(resolveNewTranslationPath(ORIGINAL, 'de').split('?')[1]).get('id')
		);
		expect(ids[0]).not.toBe(ids[1]);
	});

	it('produces a path that loadNewTranslation accepts', async () => {
		const query = new URLSearchParams(resolveNewTranslationPath(ORIGINAL, 'fr-CA').split('?')[1]);
		expect(await loadNewTranslation(mockFetch(), query)).toMatchObject({ language: 'fr-CA' });
	});
});

describe('isTranslationLanguage', () => {
	it.each([
		['de', true],
		['de-AT', true],
		['und', false],
		['xx', false],
		['', false],
		[null, false]
	])('judges %s', (language, expected) => {
		expect(isTranslationLanguage(language)).toBe(expected);
	});
});

describe('loadNewTranslation', () => {
	it('opens an ordinary new article without a translation', async () => {
		const fetch = mockFetch();
		expect(await loadNewTranslation(fetch, new URLSearchParams({ id: 'n1' }))).toBeUndefined();
		expect(fetch).not.toHaveBeenCalled();
	});

	it('loads the pinned revision of the original', async () => {
		const fetch = mockFetch();
		const translation = await loadNewTranslation(fetch, createQuery({}));
		expect(translation).toMatchObject({
			language: 'de',
			original: { id: ARTICLE_ID, revision: { id: REVISION_ID } }
		});
		expect(fetch.mock.calls.map(([path]) => path)).toEqual([
			`/api/v1/articles/${ARTICLE_ID}/redaction-generation`,
			`/api/v1/articles/${ARTICLE_ID}/revisions/${REVISION_ID}`
		]);
	});

	it.each([
		['an article that is not an id', { translate: 'granite' }],
		['a revision that is not an id', { revision: 'latest' }],
		['an empty revision', { revision: '' }]
	])('rejects %s', async (_, parameters) => {
		const fetch = mockFetch();
		await expect(loadNewTranslation(fetch, createQuery(parameters))).rejects.toMatchObject({
			status: 404
		});
		expect(fetch).not.toHaveBeenCalled();
	});

	it('rejects a missing revision', async () => {
		const query = createQuery({});
		query.delete('revision');
		await expect(loadNewTranslation(mockFetch(), query)).rejects.toMatchObject({ status: 404 });
	});

	it.each([['und'], ['xx'], ['']])('rejects the language %j', async (language) => {
		const fetch = mockFetch();
		await expect(loadNewTranslation(fetch, createQuery({ language }))).rejects.toMatchObject({
			status: 404
		});
		expect(fetch).not.toHaveBeenCalled();
	});

	it('rejects a missing language', async () => {
		const query = createQuery({});
		query.delete('language');
		await expect(loadNewTranslation(mockFetch(), query)).rejects.toMatchObject({ status: 404 });
	});

	it('reports a missing original as not found', async () => {
		const fetch = mockFetch(new Response(null, { status: 404 }));
		await expect(loadNewTranslation(fetch, createQuery({}))).rejects.toMatchObject({ status: 404 });
	});

	it('reports an unavailable original as temporarily unavailable', async () => {
		const fetch = mockFetch(new Response(null, { status: 503 }));
		await expect(loadNewTranslation(fetch, createQuery({}))).rejects.toMatchObject({ status: 503 });
	});
});
