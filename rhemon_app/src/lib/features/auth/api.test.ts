// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import { confirmPasswordReset, requestPasswordReset } from './api.ts';

const TOKEN = '0123456789abcdef'.repeat(4);

function stubApi(status: number, body: unknown, headers: Record<string, string> = {}) {
	const fetch = vi.fn<typeof globalThis.fetch>(() =>
		Promise.resolve(Response.json(body, { status, headers }))
	);
	vi.stubGlobal('fetch', fetch);
	return fetch;
}

afterEach(() => vi.unstubAllGlobals());

describe('requestPasswordReset', () => {
	it('sends only the email address', async () => {
		const fetch = stubApi(202, { status: 'accepted' });

		expect(await requestPasswordReset('ada@example.com')).toMatchObject({ ok: true });
		const [path, init] = fetch.mock.calls[0];
		expect(path).toBe('/api/v1/auth/password-reset/request');
		expect(init?.method).toBe('POST');
		expect(init?.body).toBe(JSON.stringify({ email: 'ada@example.com' }));
	});
});

describe('confirmPasswordReset', () => {
	it('sends the token in the request body only', async () => {
		const fetch = stubApi(200, { status: 'password_reset' });

		const result = await confirmPasswordReset({ token: TOKEN, newPassword: ' spaces stay here ' });

		expect(result.ok).toBe(true);
		const [path, init] = fetch.mock.calls[0];
		expect(path).toBe('/api/v1/auth/password-reset/confirm');
		expect(init?.method).toBe('POST');
		expect(JSON.stringify(init?.headers)).not.toContain(TOKEN);
		expect(init?.body).toBe(JSON.stringify({ token: TOKEN, new_password: ' spaces stay here ' }));
	});

	it('reports rejected tokens and retry delays', async () => {
		stubApi(400, { error: { code: 'invalid_token', message: 'invalid' } });
		expect(await confirmPasswordReset({ token: TOKEN, newPassword: 'x' })).toMatchObject({
			ok: false,
			failure: { code: 'invalid_token' }
		});

		stubApi(429, { error: { code: 'rate_limited', message: 'slow' } }, { 'Retry-After': '90' });
		expect(await confirmPasswordReset({ token: TOKEN, newPassword: 'x' })).toMatchObject({
			ok: false,
			failure: { code: 'rate_limited', retryAfterSeconds: 90 }
		});
	});
});
