// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import { loadInstanceSettings, selectSessionCookies } from './instance-access.ts';

const API_URL = 'http://api.internal:8080';

afterEach(() => {
	vi.restoreAllMocks();
});

describe('session cookies', () => {
	it.each([
		['__Host-rhemon_session=a; rhemon-locale=de; theme=dark', '__Host-rhemon_session=a'],
		['rhemon-locale=de;rhemon_session=b', 'rhemon_session=b'],
		['__Host-rhemon_session=a; rhemon_session=b', '__Host-rhemon_session=a; rhemon_session=b']
	])('are picked out of %s', (header, expected) => {
		expect(selectSessionCookies(header)).toBe(expected);
	});

	it.each([
		null,
		'',
		'rhemon-locale=de',
		'x__Host-rhemon_session=a',
		'rhemon_session_copy=a',
		'rhemon_session'
	])('are missing from %j', (header) => {
		expect(selectSessionCookies(header)).toBeNull();
	});
});

describe('loading the instance settings', () => {
	it('reads them from the api without credentials', async () => {
		const fetch = vi.fn<typeof globalThis.fetch>(() =>
			Promise.resolve(Response.json({ access: 'private', registration: 'closed' }))
		);

		await expect(loadInstanceSettings(API_URL, fetch)).resolves.toEqual({
			access: 'private',
			registration: 'closed'
		});
		const [url, init] = fetch.mock.calls[0];
		expect(url).toBe(`${API_URL}/api/v1/instance`);
		expect(new Headers(init?.headers).has('cookie')).toBe(false);
	});

	it.each([
		['an error response', () => Promise.resolve(new Response(null, { status: 500 }))],
		['an unreadable body', () => Promise.resolve(new Response('<html>'))],
		['an unknown body', () => Promise.resolve(Response.json({ access: 'secret' }))],
		['an unreachable api', () => Promise.reject(new TypeError('refused'))]
	])('treats %s as unknown', async (_, answer) => {
		vi.spyOn(console, 'error').mockImplementation(() => undefined);
		const fetch = vi.fn<typeof globalThis.fetch>(answer);

		await expect(loadInstanceSettings(API_URL, fetch)).resolves.toBeNull();
	});
});
