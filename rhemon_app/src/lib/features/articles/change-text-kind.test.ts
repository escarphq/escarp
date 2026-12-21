// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import { changeArticleTextKind } from './change-text-kind.ts';

const fetchMock = vi.fn<typeof fetch>();
const CHANGE = { textKind: 'essay', expectedKind: 'article' } as const;

function respondWith(status: number, body: unknown) {
	fetchMock.mockReset().mockResolvedValue(
		new Response(JSON.stringify(body), {
			status,
			headers: { 'content-type': 'application/json' }
		})
	);
	vi.stubGlobal('fetch', fetchMock);
}

afterEach(() => void vi.unstubAllGlobals());

describe('changeArticleTextKind', () => {
	it('sends the new and the expected text type with the CSRF token', async () => {
		respondWith(200, { id: 'article-1', text_kind: 'essay' });
		expect(await changeArticleTextKind('csrf', 'article-1', CHANGE)).toEqual({
			ok: true,
			textKind: 'essay'
		});
		expect(fetchMock).toHaveBeenCalledOnce();
		const [url, init] = fetchMock.mock.calls[0];
		expect(url).toBe('/api/v1/articles/article-1/text-kind');
		expect(init).toMatchObject({ method: 'PUT', headers: { 'X-CSRF-Token': 'csrf' } });
		expect(JSON.parse(init?.body as string)).toEqual({
			text_kind: 'essay',
			expected_kind: 'article'
		});
	});

	it('keeps the code and details of a conflict', async () => {
		const error = { code: 'text_kind_conflict', message: '', details: { current: 'fiction' } };
		respondWith(409, { error });
		expect(await changeArticleTextKind('csrf', 'article-1', CHANGE)).toMatchObject({
			ok: false,
			failure: { status: 409, code: 'text_kind_conflict', details: { current: 'fiction' } }
		});
	});

	it('does not accept a response without a known text type', async () => {
		respondWith(200, { id: 'article-1', text_kind: 'poem' });
		expect(await changeArticleTextKind('csrf', 'article-1', CHANGE)).toMatchObject({
			ok: false,
			failure: { code: 'unexpected_response' }
		});
	});
});
