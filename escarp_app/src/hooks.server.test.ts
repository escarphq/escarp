// SPDX-License-Identifier: AGPL-3.0-only

import type { RequestEvent } from '@sveltejs/kit';
import { describe, expect, it, vi } from 'vitest';

vi.mock('$app/env/private', () => ({ ESCARP_API_URL: 'http://api.internal:8080' }));

const { handleFetch } = await import('./hooks.server.ts');

const APP_ORIGIN = 'http://localhost:5173';

function sendServerFetch(request: Request): Request {
	const fetch = vi.fn<typeof globalThis.fetch>(() => Promise.resolve(new Response(null)));
	const event = { url: new URL(`${APP_ORIGIN}/articles/granite`) } as RequestEvent;
	void handleFetch({ event, request, fetch });
	const forwarded = fetch.mock.calls[0]?.[0];
	if (!(forwarded instanceof Request)) throw new Error('expected a forwarded request');
	return forwarded;
}

function createBrowserRequest(path: string, method = 'GET'): Request {
	return new Request(`${APP_ORIGIN}${path}`, {
		method,
		headers: {
			accept: 'application/json',
			cookie: '__Host-escarp_session=secret',
			authorization: 'Bearer secret',
			'x-csrf-token': 'secret'
		}
	});
}

describe('handleFetch', () => {
	it('sends public api reads to the configured api without credentials', () => {
		const forwarded = sendServerFetch(createBrowserRequest('/api/v1/articles/granite?limit=5'));

		expect(forwarded.url).toBe('http://api.internal:8080/api/v1/articles/granite?limit=5');
		expect(forwarded.method).toBe('GET');
		expect(forwarded.credentials).toBe('omit');
		expect([...forwarded.headers]).toEqual([['accept', 'application/json']]);
	});

	it('leaves api writes untouched', () => {
		const request = createBrowserRequest('/api/v1/auth/logout', 'POST');

		expect(sendServerFetch(request)).toBe(request);
	});

	it('leaves requests outside the api untouched', () => {
		const request = createBrowserRequest('/articles/granite');

		expect(sendServerFetch(request)).toBe(request);
	});

	it('leaves requests to other origins untouched', () => {
		const request = new Request('http://localhost:8080/api/v1/articles/granite');

		expect(sendServerFetch(request)).toBe(request);
	});
});
