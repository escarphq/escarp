// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it, vi } from 'vitest';
import granite from '#lib/fixtures/documents/granite.json';
import { load as loadForEditor } from '../../../../routes/edit/[article]/+page.ts';
import { load } from '../../../../routes/studio/[article]/+page.ts';

const ID = '01a28861-2eb4-7eae-969b-b9d355036e99';
const ARTICLE = {
	id: ID,
	slug: 'granite',
	language: 'de',
	title: 'Granite',
	revision: {
		id: '01a28861-2eb4-7eae-969b-b9d355036e98',
		parent_id: null,
		author: null,
		summary: '',
		created_at: '2026-12-18T10:00:00Z'
	},
	document: granite
};

function openArticle(article: string) {
	const fetchMock = vi.fn<typeof fetch>(() => Promise.resolve(Response.json(ARTICLE)));
	const event = { params: { article }, fetch: fetchMock, parent: () => Promise.resolve({}) };
	return { fetchMock, loading: load(event as unknown as Parameters<typeof load>[0]) };
}

describe('opening an article in Studio', () => {
	it('loads an article by its id', async () => {
		const { loading } = openArticle(ID);
		expect(await loading).toMatchObject({ article: { id: ID, slug: 'granite' } });
	});

	it('reads the redaction generation before the article', async () => {
		const requests: string[] = [];
		const fetchMock = vi.fn<typeof fetch>((input) => {
			const path = input instanceof Request ? input.url : String(input);
			requests.push(path);
			return Promise.resolve(
				path.endsWith('/redaction-generation')
					? Response.json({ redaction_generation: 1_798_761_600_000_001 })
					: Response.json(ARTICLE)
			);
		});
		const event = { params: { article: ID }, fetch: fetchMock, parent: () => Promise.resolve({}) };
		const loaded = await load(event as unknown as Parameters<typeof load>[0]);
		expect(requests).toEqual([
			`/api/v1/articles/${ID}/redaction-generation`,
			`/api/v1/articles/${ID}`
		]);
		expect(loaded).toMatchObject({ article: { redactionGeneration: 1_798_761_600_000_001 } });
	});

	it.each([
		['granite', 'granite'],
		['de:granite', 'de%3Agranite'],
		['random', 'und%3Arandom']
	])('redirects %s to the id', async (article, reference) => {
		const { fetchMock, loading } = openArticle(article);
		await expect(loading).rejects.toMatchObject({ status: 308, location: `/studio/${ID}` });
		expect(fetchMock).toHaveBeenCalledWith(`/api/v1/articles/${reference}`, expect.anything());
	});
});

describe('opening an article in the Simple editor', () => {
	it('reads the redaction generation before the article', async () => {
		const requests: string[] = [];
		const fetchMock = vi.fn<typeof fetch>((input) => {
			const path = input instanceof Request ? input.url : String(input);
			requests.push(path);
			return Promise.resolve(
				path.endsWith('/redaction-generation')
					? Response.json({ redaction_generation: 7 })
					: Response.json(ARTICLE)
			);
		});
		const event = { params: { article: ID }, fetch: fetchMock, parent: () => Promise.resolve({}) };
		const loaded = await loadForEditor(event as unknown as Parameters<typeof loadForEditor>[0]);
		expect(requests).toEqual([
			`/api/v1/articles/${ID}/redaction-generation`,
			`/api/v1/articles/${ID}`
		]);
		expect(loaded).toMatchObject({ article: { redactionGeneration: 7 } });
	});
});
