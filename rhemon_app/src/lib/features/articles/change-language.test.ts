// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import { changeArticleLanguage, type ArticleLanguageChange } from './change-language.ts';

const fetchMock = vi.fn<typeof fetch>();

async function send(change: ArticleLanguageChange): Promise<unknown> {
	fetchMock.mockReset().mockResolvedValue(new Response(null, { status: 204 }));
	vi.stubGlobal('fetch', fetchMock);
	expect(await changeArticleLanguage('csrf', 'article-1', change)).toEqual({ ok: true });
	expect(fetchMock).toHaveBeenCalledExactlyOnceWith(
		'/api/v1/articles/article-1/language',
		expect.objectContaining({ method: 'PUT' })
	);
	return JSON.parse(fetchMock.mock.calls[0][1]?.body as string);
}

afterEach(() => void vi.unstubAllGlobals());

describe('changeArticleLanguage', () => {
	it('leaves the address out when it stays the same', async () => {
		expect(await send({ language: 'de', expectedLanguage: 'und' })).toEqual({
			language: 'de',
			expected_language: 'und'
		});
	});

	it('sends language and address together', async () => {
		const address = { slug: 'berlin-city', expectedSlug: 'berlin', reason: 'Already used' };
		expect(await send({ language: 'de', expectedLanguage: 'en', address })).toEqual({
			language: 'de',
			expected_language: 'en',
			slug: 'berlin-city',
			expected_slug: 'berlin',
			reason: 'Already used'
		});
	});
});
