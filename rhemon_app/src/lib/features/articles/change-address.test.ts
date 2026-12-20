// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import { changeArticleLanguage, changeArticleSlug } from './change-address.ts';

const fetchMock = vi.fn<typeof fetch>();

async function send(
	property: 'language' | 'slug',
	change: () => ReturnType<typeof changeArticleSlug>
): Promise<unknown> {
	fetchMock.mockReset().mockResolvedValue(new Response(null, { status: 204 }));
	vi.stubGlobal('fetch', fetchMock);
	expect(await change()).toEqual({ ok: true });
	expect(fetchMock).toHaveBeenCalledExactlyOnceWith(
		`/api/v1/articles/article-1/${property}`,
		expect.objectContaining({ method: 'PUT' })
	);
	return JSON.parse(fetchMock.mock.calls[0][1]?.body as string);
}

afterEach(() => void vi.unstubAllGlobals());

describe('changeArticleLanguage', () => {
	it('leaves the address out when it stays the same', async () => {
		const change = { language: 'de', expectedLanguage: 'und' };
		expect(
			await send('language', () => changeArticleLanguage('csrf', 'article-1', change))
		).toEqual({
			language: 'de',
			expected_language: 'und'
		});
	});

	it('sends language and address together', async () => {
		const address = { slug: 'berlin-city', expectedSlug: 'berlin', reason: 'Already used' };
		const change = { language: 'de', expectedLanguage: 'en', address };
		expect(
			await send('language', () => changeArticleLanguage('csrf', 'article-1', change))
		).toEqual({
			language: 'de',
			expected_language: 'en',
			slug: 'berlin-city',
			expected_slug: 'berlin',
			reason: 'Already used'
		});
	});
});

describe('changeArticleSlug', () => {
	it('sends the new slug with the address that was shown', async () => {
		const change = {
			slug: 'berlin-city',
			expectedSlug: 'berlin',
			expectedLanguage: 'de',
			reason: 'More specific'
		};
		expect(await send('slug', () => changeArticleSlug('csrf', 'article-1', change))).toEqual({
			slug: 'berlin-city',
			expected_slug: 'berlin',
			expected_language: 'de',
			reason: 'More specific'
		});
	});
});
