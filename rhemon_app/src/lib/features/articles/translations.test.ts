// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it, vi } from 'vitest';
import type { ApiFetch } from '#lib/api/client.ts';
import { loadArticleTranslations } from './translations.ts';

const GROUP_ID = '0193f1a0-0000-7000-8000-000000000001';
const ARTICLE_ID = '0193f1a0-0000-7000-8000-000000000002';

const version = { article_id: ARTICLE_ID, language: 'en-GB', slug: 'granite', title: 'Granite' };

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

describe('loadArticleTranslations', () => {
	it.each([GROUP_ID, null])('reads the versions of group %j without credentials', async (id) => {
		const fetch = respondWith(200, { group_id: id, translations: [version] });

		const result = await loadArticleTranslations(fetch, 'en-GB:granite');

		expect(fetch).toHaveBeenCalledWith(
			'/api/v1/articles/en-GB%3Agranite/translations',
			expect.objectContaining({ credentials: 'omit' })
		);
		expect(result).toEqual({
			ok: true,
			value: {
				groupId: id,
				versions: [{ articleId: ARTICLE_ID, language: 'en-GB', slug: 'granite', title: 'Granite' }]
			}
		});
	});

	it.each([
		[404, { error: { code: 'not_found', message: '' } }, 'not-found'],
		[503, { error: { code: 'service_busy', message: '' } }, 'unavailable'],
		[200, { translations: [version] }, 'unavailable'],
		[200, { group_id: null, translations: [{ ...version, slug: null }] }, 'unavailable']
	])('reports a response with status %i and body %j', async (status, body, failure) => {
		expect(await loadArticleTranslations(respondWith(status, body), 'granite')).toEqual({
			ok: false,
			failure
		});
	});
});
