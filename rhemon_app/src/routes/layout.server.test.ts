// SPDX-License-Identifier: AGPL-3.0-only

import { isRedirect } from '@sveltejs/kit';
import { describe, expect, it, vi } from 'vitest';
import type { InstanceSettings } from '#lib/features/instance-access/instance.ts';
import { load } from './+layout.server.ts';
import type { LayoutServerLoadEvent } from './$types';

const PRIVATE: InstanceSettings = { access: 'private', registration: 'invitation_only' };
const PUBLIC: InstanceSettings = { access: 'public', registration: 'open' };

type SessionAnswer = () => Promise<Response>;

const SIGNED_OUT: SessionAnswer = () =>
	Promise.resolve(
		Response.json({ error: { code: 'unauthenticated', message: '' } }, { status: 401 })
	);
const WAITING: SessionAnswer = () =>
	Promise.resolve(Response.json({ session: {}, csrf_token: 'secret', admitted: false }));
const ADMITTED: SessionAnswer = () =>
	Promise.resolve(Response.json({ session: {}, csrf_token: 'secret', admitted: true }));
const FAILING: SessionAnswer = () => Promise.resolve(new Response(null, { status: 500 }));

function createEvent(
	settings: InstanceSettings | null,
	routeId: string | null,
	answer: SessionAnswer = SIGNED_OUT,
	path = '/articles/en/granite?revision=1'
) {
	const fetch = vi.fn<typeof globalThis.fetch>(answer);
	const event = {
		locals: { instance: Promise.resolve(settings) },
		url: new URL(path, 'http://localhost:5173'),
		route: { id: routeId },
		fetch
	} as unknown as LayoutServerLoadEvent;
	return { event, fetch };
}

async function readRedirect(promise: Promise<unknown>): Promise<string> {
	try {
		await promise;
	} catch (thrown: unknown) {
		if (isRedirect(thrown)) return thrown.location;
		throw thrown;
	}
	throw new Error('expected a redirect');
}

describe('the access gate', () => {
	it('stays out of the way on a public instance', async () => {
		const { event, fetch } = createEvent(PUBLIC, '/articles/[[language=content_language]]/[slug]');

		await expect(load(event)).resolves.toEqual({ instance: PUBLIC, admission: null });
		expect(fetch).not.toHaveBeenCalled();
	});

	it('stays out of the way while the instance settings are unknown', async () => {
		const { event, fetch } = createEvent(null, '/');

		await expect(load(event)).resolves.toEqual({ instance: null, admission: null });
		expect(fetch).not.toHaveBeenCalled();
	});

	it('sends signed out visitors to the access page and back afterwards', async () => {
		const { event } = createEvent(PRIVATE, '/articles/[[language=content_language]]/[slug]');

		expect(await readRedirect(load(event))).toBe(
			`/access?${new URLSearchParams({ return: '/articles/en/granite?revision=1' })}`
		);
	});

	it.each([
		['waiting for access', WAITING],
		['whose access cannot be checked', FAILING]
	])('sends accounts %s to the access page', async (_, answer) => {
		const { event } = createEvent(PRIVATE, '/', answer, '/');

		expect(await readRedirect(load(event))).toBe('/access?return=%2F');
	});

	it('lets admitted accounts read', async () => {
		const { event } = createEvent(PRIVATE, '/search', ADMITTED);

		await expect(load(event)).resolves.toEqual({ instance: PRIVATE, admission: 'admitted' });
	});

	it('lets everyone reach the sign in and invitation pages', async () => {
		const { event } = createEvent(PRIVATE, '/invite');

		await expect(load(event)).resolves.toEqual({ instance: PRIVATE, admission: 'signed-out' });
	});

	it('lets accounts waiting for access manage their sessions', async () => {
		const { event } = createEvent(PRIVATE, '/settings/sessions', WAITING);

		await expect(load(event)).resolves.toEqual({ instance: PRIVATE, admission: 'waiting' });
	});

	it('never hands the CSRF token of the session to the page', async () => {
		const { event } = createEvent(PRIVATE, '/settings/sessions', WAITING);

		expect(JSON.stringify(await load(event))).not.toContain('secret');
	});
});
