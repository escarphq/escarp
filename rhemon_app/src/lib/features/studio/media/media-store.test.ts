// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ADA, BEN, failWith } from '../drafts/fake-services.ts';
import { createMedia, FakeMediaServer, mediaId } from './fake-media.ts';
import { MediaAccess } from './media-access.svelte.ts';
import { MediaStore } from './media-store.svelte.ts';

function open(server: FakeMediaServer, owner = ADA) {
	const access = new MediaAccess({
		loadCredentials: server.loadCredentials,
		readOwner: () => owner
	});
	return { access, store: new MediaStore(server, access) };
}

function deferred() {
	let resolve = () => {};
	const promise = new Promise<void>((done) => (resolve = done));
	return { promise, resolve };
}

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

describe('MediaStore', () => {
	it('resolves own private, public and unknown media', async () => {
		const server = new FakeMediaServer();
		server.add(createMedia(1));
		server.add(createMedia(2, { visibility: 'public' }), BEN.id);
		server.add(createMedia(3), BEN.id);
		const { store } = open(server);

		expect(store.describeProblem(mediaId(1))).toBe('loading');
		await store.ensure([mediaId(1), mediaId(2), mediaId(3), 'not-a-uuid']);

		expect(store.resolve(mediaId(1))?.src).toBe(`/api/v1/media/${mediaId(1)}/variants/w320`);
		expect(store.describeProblem(mediaId(2))).toBeUndefined();
		expect(store.describeProblem(mediaId(3))).toBe('missing');
		expect(store.describeProblem('not-a-uuid')).toBe('missing');
	});

	it('loads every medium only once', async () => {
		const server = new FakeMediaServer();
		server.add(createMedia(1));
		const { store } = open(server);

		await store.ensure([mediaId(1), mediaId(1).toUpperCase()]);
		await store.ensure([mediaId(1)]);

		expect(server.count('resolveOwn')).toBe(1);
	});

	it('polls until processing has finished', async () => {
		const server = new FakeMediaServer();
		server.add(createMedia(1, { status: 'processing', variants: [] }));
		const { store } = open(server);
		await store.ensure([mediaId(1)]);
		expect(store.describeProblem(mediaId(1))).toBe('processing');
		const settled = store.settled(mediaId(1));

		await vi.advanceTimersByTimeAsync(700);
		server.change(mediaId(1), createMedia(1));
		await vi.advanceTimersByTimeAsync(1000);

		expect((await settled)?.status).toBe('ready');
		const requests = server.count('resolveOwn');
		await vi.advanceTimersByTimeAsync(60_000);
		expect(server.count('resolveOwn')).toBe(requests);
	});

	it('reports a failed processing', async () => {
		const server = new FakeMediaServer();
		server.add(createMedia(1, { status: 'failed', failure: 'invalid_image', variants: [] }));
		const { store } = open(server);
		await store.ensure([mediaId(1)]);

		expect(store.describeProblem(mediaId(1))).toBe('failed');
		expect((await store.settled(mediaId(1)))?.failure).toBe('invalid_image');
	});

	it('keeps known images and shows public ones while signed out', async () => {
		const server = new FakeMediaServer();
		server.add(createMedia(1));
		server.add(createMedia(2, { visibility: 'public' }), BEN.id);
		server.add(createMedia(3));
		const { access, store } = open(server);
		await store.ensure([mediaId(1)]);

		server.account = null;
		await store.refresh([mediaId(1)]);
		await store.ensure([mediaId(2), mediaId(3)]);

		expect(access.state).toBe('signed-out');
		expect(store.describeProblem(mediaId(1))).toBeUndefined();
		expect(store.describeProblem(mediaId(2))).toBeUndefined();
		expect(store.describeProblem(mediaId(3))).toBe('unavailable');
	});

	it('does not take the answer for another account as missing media', async () => {
		const server = new FakeMediaServer();
		server.add(createMedia(1));
		const { access, store } = open(server);

		server.account = BEN;
		await store.ensure([mediaId(1)]);
		expect(access.state).toBe('other-account');
		expect(store.describeProblem(mediaId(1))).toBe('unavailable');

		server.account = ADA;
		await access.identify();
		await store.refresh([mediaId(1)]);
		expect(store.describeProblem(mediaId(1))).toBeUndefined();
	});

	it('never changes media of another account after an account switch', async () => {
		const server = new FakeMediaServer();
		server.add(createMedia(1));
		server.add(createMedia(2), BEN.id);
		const { access, store } = open(server);
		await store.updateAttribution(mediaId(1), { creator: 'Ada' });

		server.account = BEN;
		const outcome = await store.delete(mediaId(2));

		expect(outcome.ok).toBe(false);
		expect(access.state).toBe('other-account');
		expect(server.stored.has(mediaId(2))).toBe(true);
	});

	it('ignores answers that are older than a change', async () => {
		const server = new FakeMediaServer();
		server.add(createMedia(1));
		const { store } = open(server);
		const gate = deferred();
		server.interrupt('resolveOwn', gate.promise);

		const loading = store.ensure([mediaId(1)]);
		await store.release(mediaId(1));
		gate.resolve();
		await loading;

		const entry = store.find(mediaId(1));
		expect(entry?.kind === 'available' && entry.media.releasedAt).toBe('2026-12-19T11:00:00Z');
	});

	it('reads the current state again after a rejected change', async () => {
		const server = new FakeMediaServer();
		server.add(createMedia(1));
		const { store } = open(server);
		await store.ensure([mediaId(1)]);

		server.change(mediaId(1), { visibility: 'public', publishedAt: '2026-12-19T12:00:00Z' });
		server.interrupt('updateAttribution', failWith(409, 'media_published'));
		const outcome = await store.updateAttribution(mediaId(1), { creator: 'Ben' });

		expect(outcome.ok).toBe(false);
		const entry = store.find(mediaId(1));
		expect(entry?.kind === 'available' && entry.media.visibility).toBe('public');
	});

	it('treats media that is already gone as deleted', async () => {
		const server = new FakeMediaServer();
		const { store } = open(server);
		expect(await store.delete(mediaId(1))).toEqual({ ok: true, value: true });
		expect(store.find(mediaId(1))).toEqual({ kind: 'missing' });
	});

	it('renews an expired CSRF token once', async () => {
		const server = new FakeMediaServer();
		server.add(createMedia(1));
		const { store } = open(server);
		server.interrupt('release', failWith(403, 'csrf_token_invalid'));

		expect((await store.release(mediaId(1))).ok).toBe(true);
		expect(server.count('release')).toBe(2);
	});
});
