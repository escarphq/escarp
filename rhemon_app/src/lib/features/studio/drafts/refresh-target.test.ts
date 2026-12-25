// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it, vi } from 'vitest';
import type { PublishedArticle } from '#lib/features/articles/api.ts';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import { createNewDocument } from './new-document.ts';
import { refreshTarget } from './refresh-target.ts';

const ORIGINAL: PublishedArticle = {
	id: 'article-1',
	slug: 'granite',
	language: 'en',
	title: 'Granite',
	redactionGeneration: 0,
	translationSource: null,
	revision: {
		id: 'revision-1',
		parentId: null,
		author: null,
		summary: '',
		createdAt: '2026-12-18T12:00:00Z'
	},
	document: createNewDocument(generateUuidV7, 'article')
};

const TRANSLATION = {
	kind: 'new',
	id: 'new-1',
	translation: { original: ORIGINAL, language: 'de' }
} as const;

describe('refreshTarget', () => {
	it('revalidates the original of a translation instead of reusing the opened copy', async () => {
		const fetch = vi.fn<typeof globalThis.fetch>(() =>
			Promise.resolve(
				Response.json({
					id: ORIGINAL.id,
					slug: ORIGINAL.slug,
					language: 'en',
					title: '',
					revision: {
						id: 'revision-1',
						parent_id: null,
						author: null,
						summary: '',
						created_at: '2026-12-18T12:00:00Z'
					},
					document: createNewDocument(generateUuidV7, 'article')
				})
			)
		);
		const refreshed = await refreshTarget(fetch, TRANSLATION);
		expect(fetch.mock.calls.map(([path]) => path)).toEqual([
			'/api/v1/articles/article-1/redaction-generation',
			'/api/v1/articles/article-1/revisions/revision-1'
		]);
		expect(fetch.mock.calls[1][1]?.cache).toBe('no-cache');
		expect(refreshed).toMatchObject({
			ok: true,
			value: { id: 'new-1', translation: { language: 'de', original: { title: '' } } }
		});
	});

	it('reports a failure instead of returning the opened copy', async () => {
		const fetch = vi
			.fn<typeof globalThis.fetch>()
			.mockResolvedValue(new Response(null, { status: 503 }));
		expect(await refreshTarget(fetch, { kind: 'article', article: ORIGINAL })).toEqual({
			ok: false,
			failure: 'unavailable'
		});
	});
});
