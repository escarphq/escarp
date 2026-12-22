// SPDX-License-Identifier: AGPL-3.0-only

import type { RequestEvent } from '@sveltejs/kit';
import { describe, expect, it, vi } from 'vitest';
import type { InstanceSettings } from '#lib/features/instance-access/instance.ts';
import appTemplate from './app.html?raw';

const instance = vi.hoisted(() => ({ settings: null as InstanceSettings | null }));

vi.mock('$app/env/private', () => ({ RHEMON_API_URL: 'http://api.internal:8080' }));
vi.mock('#lib/server/instance-access.ts', async (importOriginal) => ({
	...(await importOriginal<typeof import('#lib/server/instance-access.ts')>()),
	loadInstanceSettings: () => Promise.resolve(instance.settings)
}));

const { handle } = await import('./hooks.server.ts');

const ORIGIN = 'http://localhost:5173';

async function openPage(settings: InstanceSettings | null): Promise<Response> {
	instance.settings = settings;
	const url = new URL('/articles/granite', ORIGIN);
	const event = { request: new Request(url), url, locals: {} } as RequestEvent;
	return handle({
		event,
		resolve: async (_, options) =>
			new Response(await options?.transformPageChunk?.({ html: appTemplate, done: true }), {
				headers: { 'content-type': 'text/html', 'cache-control': 'public, max-age=60' }
			})
	});
}

function readRootElement(html: string): string | undefined {
	return /<html [^>]*>/.exec(html)?.[0];
}

describe('pages', () => {
	it('stay unmarked and keep their caching on a public instance', async () => {
		const response = await openPage({ access: 'public', registration: 'open' });

		expect(readRootElement(await response.text())).toBe(
			'<html lang="en" dir="ltr" data-instance-access="public">'
		);
		expect(response.headers.get('cache-control')).toBe('public, max-age=60');
	});

	it('are marked as private and never stored on a private instance', async () => {
		const response = await openPage({ access: 'private', registration: 'invitation_only' });

		expect(readRootElement(await response.text())).toBe(
			'<html lang="en" dir="ltr" data-instance-access="private">'
		);
		expect(response.headers.get('cache-control')).toBe('private, no-store');
	});

	it('are never stored while the instance settings are unknown', async () => {
		const response = await openPage(null);

		expect(readRootElement(await response.text())).toBe(
			'<html lang="en" dir="ltr" data-instance-access="unknown">'
		);
		expect(response.headers.get('cache-control')).toBe('private, no-store');
	});
});
