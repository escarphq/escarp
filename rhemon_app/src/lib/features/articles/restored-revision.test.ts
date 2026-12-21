// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it, vi } from 'vitest';
import type { ApiFetch } from '#lib/api/client.ts';
import { readArticle, refreshArticleResponses } from './api.ts';

const ARTICLE_ID = '0193f1a0-0000-7000-8000-000000000001';
const REVISION_ID = '0193f1a0-0000-7000-8000-000000000002';
const SOURCE_REVISION_ID = '0193f1a0-0000-7000-8000-000000000005';
const SOURCE_CREATED_AT = '2026-11-01T08:30:00Z';
const HISTORY_PAGE_SIZE_PATTERN = /^\/api\/v1\/articles\/en%3Agranite\/revisions\?limit=\d+$/;

function createArticleBody(revisionFields: Record<string, unknown>) {
	return {
		id: ARTICLE_ID,
		slug: 'granite',
		language: 'en',
		title: 'Granite',
		revision: {
			id: REVISION_ID,
			parent_id: null,
			author: null,
			summary: '',
			created_at: '2026-12-18T10:00:00Z',
			...revisionFields
		},
		document: { schema: 1, root: ARTICLE_ID, nodes: {}, sources: {} }
	};
}

describe('restored revision parsing', () => {
	it('reads the version a revision was restored from', () => {
		const article = readArticle(
			createArticleBody({
				restored_from: { revision_id: SOURCE_REVISION_ID, created_at: SOURCE_CREATED_AT }
			})
		);

		expect(article?.revision.restoredFrom).toEqual({
			revisionId: SOURCE_REVISION_ID,
			createdAt: SOURCE_CREATED_AT
		});
	});

	it.each([
		['null', { restored_from: null }],
		['missing', {}]
	])('treats a %s restored_from as an ordinary revision', (_name, fields) => {
		const article = readArticle(createArticleBody(fields));

		expect(article).not.toBeNull();
		expect(article?.revision.restoredFrom).toBeUndefined();
	});

	it.each([
		['a string', 'revision'],
		['an object without a revision id', { created_at: SOURCE_CREATED_AT }],
		['an object without a timestamp', { revision_id: SOURCE_REVISION_ID }],
		['an object with a numeric id', { revision_id: 7, created_at: SOURCE_CREATED_AT }]
	])('rejects the whole article when restored_from is %s', (_name, restoredFrom) => {
		expect(readArticle(createArticleBody({ restored_from: restoredFrom }))).toBeNull();
	});
});

describe('refreshArticleResponses', () => {
	it('reloads the article and both history pages from the network', async () => {
		const fetch = vi.fn<ApiFetch>(() => Promise.resolve(Response.json({})));

		await refreshArticleResponses(fetch, 'en:granite');

		const requests = fetch.mock.calls.map(([path, init]) => [path as string, init?.cache]);
		expect(requests).toHaveLength(3);
		expect(requests.map(([, cache]) => cache)).toEqual(['reload', 'reload', 'reload']);
		const paths = requests.map(([path]) => path);
		expect(paths).toContain('/api/v1/articles/en%3Agranite');
		expect(paths).toContain('/api/v1/articles/en%3Agranite/revisions?limit=1');
		expect(paths.filter((path) => HISTORY_PAGE_SIZE_PATTERN.test(path as string))).toHaveLength(2);
	});

	it('still completes when a request fails', async () => {
		const fetch = vi.fn<ApiFetch>(() => Promise.reject(new TypeError('offline')));

		await expect(refreshArticleResponses(fetch, 'en:granite')).resolves.toBeUndefined();
	});
});
