// SPDX-License-Identifier: AGPL-3.0-only

import { setFlagsFromString } from 'node:v8';
import { runInNewContext } from 'node:vm';
import type { RequestEvent } from '@sveltejs/kit';
import { describe, expect, it, vi } from 'vitest';
import type { InstanceSettings } from '#lib/features/instance-access/instance.ts';

vi.mock('$app/env/private', () => ({ RHEMON_API_URL: 'http://api.internal:8080' }));

const { handleFetch } = await import('./hooks.server.ts');

const APP_ORIGIN = 'http://localhost:5173';
const PUBLIC_INSTANCE: InstanceSettings = { access: 'public', registration: 'open' };
const PRIVATE_INSTANCE: InstanceSettings = { access: 'private', registration: 'invitation_only' };

function createEvent(instance: InstanceSettings | null = PUBLIC_INSTANCE): RequestEvent {
	return {
		url: new URL(`${APP_ORIGIN}/articles/granite`),
		request: createBrowserRequest('/articles/granite'),
		locals: { instance: Promise.resolve(instance) }
	} as RequestEvent;
}

async function sendServerFetch(
	request: Request,
	instance: InstanceSettings | null = PUBLIC_INSTANCE
): Promise<Request> {
	const fetch = vi.fn<typeof globalThis.fetch>(() => Promise.resolve(new Response(null)));
	await handleFetch({ event: createEvent(instance), request, fetch });
	const forwarded = fetch.mock.calls[0]?.[0];
	if (!(forwarded instanceof Request)) throw new Error('expected a forwarded request');
	return forwarded;
}

function createBrowserRequest(path: string, method = 'GET'): Request {
	return new Request(`${APP_ORIGIN}${path}`, {
		method,
		headers: {
			accept: 'application/json',
			'accept-language': 'de',
			cookie: '__Host-rhemon_session=secret; rhemon-locale=de',
			authorization: 'Bearer secret',
			'x-csrf-token': 'secret'
		}
	});
}

function rejectWhenAborted({ signal }: Request): Promise<Response> {
	return new Promise((_, reject) => {
		signal.addEventListener('abort', () => {
			reject(new DOMException('aborted', 'AbortError'));
		});
	});
}

async function collectGarbageWhile<T>(action: () => Promise<T>): Promise<T> {
	setFlagsFromString('--expose-gc');
	const collectGarbage = runInNewContext('gc') as () => void;
	const interval = setInterval(collectGarbage, 10);
	try {
		return await action();
	} finally {
		clearInterval(interval);
	}
}

describe('handleFetch', () => {
	it('sends public api reads to the configured api without credentials', async () => {
		const forwarded = await sendServerFetch(
			createBrowserRequest('/api/v1/articles/granite?limit=5')
		);

		expect(forwarded.url).toBe('http://api.internal:8080/api/v1/articles/granite?limit=5');
		expect(forwarded.method).toBe('GET');
		expect(forwarded.credentials).toBe('omit');
		expect([...forwarded.headers]).toEqual([['accept', 'application/json']]);
	});

	it('forwards only the session cookie of the visitor on a private instance', async () => {
		const forwarded = await sendServerFetch(
			createBrowserRequest('/api/v1/articles/granite'),
			PRIVATE_INSTANCE
		);

		expect([...forwarded.headers]).toEqual([
			['accept', 'application/json'],
			['cookie', '__Host-rhemon_session=secret']
		]);
	});

	it('forwards no cookie while the instance settings are unknown', async () => {
		const forwarded = await sendServerFetch(createBrowserRequest('/api/v1/articles/granite'), null);

		expect(forwarded.headers.has('cookie')).toBe(false);
	});

	it('leaves api writes on a private instance untouched', async () => {
		const request = createBrowserRequest('/api/v1/articles', 'POST');

		expect(await sendServerFetch(request, PRIVATE_INSTANCE)).toBe(request);
	});

	it('answers a timed out api read with a gateway timeout that can be serialized', async () => {
		const controller = new AbortController();
		controller.abort();
		const request = new Request(`${APP_ORIGIN}/api/v1/media/resolve?ids=a`, {
			signal: controller.signal
		});
		const fetch = vi.fn<typeof globalThis.fetch>(() => Promise.reject(new DOMException('aborted')));
		const event = createEvent();

		const response = await handleFetch({ event, request, fetch });

		expect(response.status).toBe(504);
		expect(await response.json()).toMatchObject({ error: { code: 'upstream_timeout' } });
	});

	it('times out even when garbage is collected while the api is silent', async () => {
		const event = createEvent();

		const response = await collectGarbageWhile(async () =>
			handleFetch({
				event,
				request: new Request(`${APP_ORIGIN}/api/v1/media/resolve?ids=a`, {
					signal: AbortSignal.timeout(200)
				}),
				fetch: (input) => rejectWhenAborted(input as Request)
			})
		);

		expect(response.status).toBe(504);
	});

	it('times out when the api stops in the middle of a response', async () => {
		const event = createEvent();
		const request = new Request(`${APP_ORIGIN}/api/v1/media/resolve?ids=a`, {
			signal: AbortSignal.timeout(50)
		});

		const response = await handleFetch({
			event,
			request,
			fetch: (input) => {
				const { signal } = input as Request;
				const body = new ReadableStream({
					start(controller) {
						controller.enqueue(new TextEncoder().encode('{"media":['));
						signal.addEventListener('abort', () => {
							controller.error(new DOMException('aborted', 'AbortError'));
						});
					}
				});
				return Promise.resolve(new Response(body));
			}
		});

		expect(response.status).toBe(504);
	});

	it('stops reading an api response that exceeds the size limit', async () => {
		const event = createEvent();
		const chunk = new Uint8Array(1024 * 1024);
		let sentChunks = 0;
		const cancel = vi.fn();
		const endlessBody = new ReadableStream<Uint8Array>({
			pull(controller) {
				sentChunks += 1;
				controller.enqueue(chunk);
			},
			cancel
		});

		const response = await handleFetch({
			event,
			request: createBrowserRequest('/api/v1/articles/granite'),
			fetch: () => Promise.resolve(new Response(endlessBody))
		});

		expect(response.status).toBe(502);
		expect(await response.json()).toMatchObject({ error: { code: 'upstream_response_too_large' } });
		expect(cancel).toHaveBeenCalledOnce();
		expect(sentChunks).toBeLessThanOrEqual(18);
	});

	it('passes on an api response of exactly the size limit', async () => {
		const event = createEvent();
		const size = 16 * 1024 * 1024;

		const response = await handleFetch({
			event,
			request: createBrowserRequest('/api/v1/articles/granite'),
			fetch: () => Promise.resolve(new Response(new Uint8Array(size)))
		});

		expect(response.status).toBe(200);
		expect((await response.arrayBuffer()).byteLength).toBe(size);
	});

	it('keeps status, headers and body of api responses', async () => {
		const event = createEvent();

		const response = await handleFetch({
			event,
			request: createBrowserRequest('/api/v1/articles/granite'),
			fetch: () =>
				Promise.resolve(
					Response.json({ title: 'Granite' }, { status: 429, headers: { 'retry-after': '5' } })
				)
		});

		expect(response.status).toBe(429);
		expect(response.headers.get('retry-after')).toBe('5');
		expect(await response.json()).toEqual({ title: 'Granite' });
	});

	it('answers an unreachable api with a bad gateway response', async () => {
		const fetch = vi.fn<typeof globalThis.fetch>(() => Promise.reject(new TypeError('refused')));
		const event = createEvent();

		const response = await handleFetch({
			event,
			request: createBrowserRequest('/api/v1/articles/granite'),
			fetch
		});

		expect(response.status).toBe(502);
		expect(await response.json()).toMatchObject({ error: { code: 'upstream_unreachable' } });
	});

	it('leaves api writes untouched', async () => {
		const request = createBrowserRequest('/api/v1/auth/logout', 'POST');

		expect(await sendServerFetch(request)).toBe(request);
	});

	it('leaves requests outside the api untouched', async () => {
		const request = createBrowserRequest('/articles/granite');

		expect(await sendServerFetch(request)).toBe(request);
	});

	it('leaves requests to other origins untouched', async () => {
		const request = new Request('http://localhost:8080/api/v1/articles/granite');

		expect(await sendServerFetch(request)).toBe(request);
	});
});
