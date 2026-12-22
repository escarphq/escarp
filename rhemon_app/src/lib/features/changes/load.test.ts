// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it, vi } from 'vitest';
import type { ApiFetch } from '#lib/api/client.ts';
import { createChangeJson } from '#lib/testing/changes.ts';
import { loadChanges } from './load.ts';

function respond(status: number, body: unknown) {
	return vi.fn<ApiFetch>(() =>
		Promise.resolve(
			new Response(JSON.stringify(body), {
				status,
				headers: { 'content-type': 'application/json' }
			})
		)
	);
}

function request(fetch: ApiFetch, search = '') {
	return loadChanges({
		fetch,
		url: new URL(`https://rhemon.example/changes${search}`),
		scope: { kind: 'all' },
		basePath: '/changes'
	});
}

function requestContributions(fetch: ApiFetch, search = '') {
	return loadChanges({
		fetch,
		url: new URL(`https://rhemon.example/@ada/contributions${search}`),
		scope: { kind: 'account', username: 'ada' },
		basePath: '/@ada/contributions'
	});
}

async function readRedirect(promise: Promise<unknown>) {
	return promise.then(
		() => undefined,
		(thrown: unknown) => thrown as { status: number; location: string }
	);
}

describe('loadChanges', () => {
	it('returns the page and the query', async () => {
		const fetch = respond(200, { changes: [createChangeJson()], next_cursor: 'next' });

		const data = await request(fetch, '?kind=edited');

		expect(data.query).toEqual({ kind: 'edited', language: null, bots: null, cursor: null });
		expect(data.changes?.nextCursor).toBe('next');
		expect(data.changes?.changes).toHaveLength(1);
	});

	it('redirects an address with unusable parameters before it asks the API', async () => {
		const fetch = respond(200, { changes: [], next_cursor: null });

		const redirect = await readRedirect(request(fetch, '?kind=other&language=de&cursor='));

		expect(redirect).toMatchObject({ status: 307, location: '/changes?language=de' });
		expect(fetch).not.toHaveBeenCalled();
	});

	it('drops the bot filter from contributions, where every change has one actor', async () => {
		const fetch = respond(200, { changes: [], next_cursor: null });

		const redirect = await readRedirect(requestContributions(fetch, '?kind=edited&bots=exclude'));

		expect(redirect).toMatchObject({
			status: 307,
			location: '/@ada/contributions?kind=edited'
		});
		expect(fetch).not.toHaveBeenCalled();
	});

	it('falls back to the first page when the cursor is rejected', async () => {
		const fetch = respond(400, { error: { code: 'invalid_cursor', message: '' } });

		const redirect = await readRedirect(request(fetch, '?kind=edited&cursor=stale'));

		expect(redirect).toMatchObject({ status: 307, location: '/changes?kind=edited' });
	});

	it('does not redirect in a loop when the first page is rejected', async () => {
		const fetch = respond(400, { error: { code: 'invalid_cursor', message: '' } });

		const data = await request(fetch);

		expect(data.changes).toBeNull();
	});

	it('answers an unknown account with 404', async () => {
		const fetch = respond(404, { error: { code: 'not_found', message: '' } });

		await expect(request(fetch)).rejects.toMatchObject({ status: 404 });
	});

	it.each([500, 503])('reports status %i as a failure of the list', async (status) => {
		const data = await request(respond(status, { error: { code: 'unavailable', message: '' } }));

		expect(data.changes).toBeNull();
	});

	it('reports an unreachable API as a failure of the list', async () => {
		const fetch = vi.fn<ApiFetch>(() => Promise.reject(new TypeError('offline')));

		expect((await request(fetch)).changes).toBeNull();
	});
});
