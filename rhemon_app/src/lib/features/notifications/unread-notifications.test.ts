// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { UnreadNotifications } from './unread-notifications.svelte.ts';

const ACCOUNT = 'account-1';

let answer: () => Promise<Response>;
const send = vi.fn(() => answer());

function answerCount(unread: number, capped = false): () => Promise<Response> {
	return () => Promise.resolve(Response.json({ unread, capped }));
}

async function follow(accountId: string | null): Promise<UnreadNotifications> {
	const unread = new UnreadNotifications();
	unread.follow(accountId);
	await vi.advanceTimersByTimeAsync(0);
	return unread;
}

beforeEach(() => {
	vi.useFakeTimers();
	send.mockClear();
	answer = answerCount(3);
	vi.stubGlobal('fetch', send);
});

afterEach(() => {
	vi.useRealTimers();
	vi.unstubAllGlobals();
	vi.restoreAllMocks();
});

describe('unread notifications', () => {
	it('are never requested without an account', async () => {
		const unread = await follow(null);
		await vi.advanceTimersByTimeAsync(120_000);
		unread.refreshAfterNavigation();

		expect(send).not.toHaveBeenCalled();
	});

	it('are counted once per account and only by navigation afterwards', async () => {
		const unread = await follow(ACCOUNT);
		unread.follow(ACCOUNT);
		expect(unread.count).toBe('3');
		expect(send).toHaveBeenCalledTimes(1);

		await vi.advanceTimersByTimeAsync(59_000);
		unread.refreshAfterNavigation();
		expect(send).toHaveBeenCalledTimes(1);

		await vi.advanceTimersByTimeAsync(1000);
		expect(send).toHaveBeenCalledTimes(1);
		unread.refreshAfterNavigation();
		unread.refreshAfterNavigation();
		expect(send).toHaveBeenCalledTimes(2);
	});

	it('show no count when everything is read', async () => {
		answer = answerCount(0);

		expect((await follow(ACCOUNT)).count).toBeNull();
	});

	it('are unavailable without the endpoint and not requested again', async () => {
		answer = () => Promise.resolve(new Response(null, { status: 404 }));
		const unread = await follow(ACCOUNT);
		await vi.advanceTimersByTimeAsync(120_000);
		unread.refreshAfterNavigation();

		expect(unread.available).toBe(false);
		expect(send).toHaveBeenCalledTimes(1);
	});

	it('become available with the first answer', async () => {
		let respond: (response: Response) => void = () => {};
		answer = () => new Promise((resolve) => (respond = resolve));
		const unread = await follow(ACCOUNT);
		expect(unread.available).toBe(false);

		respond(Response.json({ unread: 0, capped: false }));
		await vi.advanceTimersByTimeAsync(0);

		expect(unread.available).toBe(true);
	});

	it('keep the last count when a later request fails', async () => {
		vi.spyOn(console, 'error').mockImplementation(() => {});
		const unread = await follow(ACCOUNT);
		answer = () => Promise.resolve(new Response(null, { status: 503 }));
		await unread.refresh();

		expect(unread.count).toBe('3');
		expect(unread.available).toBe(true);
	});

	it('of an earlier session are dropped after signing out', async () => {
		let respond: (response: Response) => void = () => {};
		answer = () => new Promise((resolve) => (respond = resolve));
		const unread = await follow(ACCOUNT);
		unread.follow(null);
		respond(Response.json({ unread: 5, capped: false }));
		await vi.advanceTimersByTimeAsync(0);

		expect(unread.count).toBeNull();
	});
});
