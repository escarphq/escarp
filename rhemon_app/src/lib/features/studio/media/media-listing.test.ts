// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { LibraryMedia } from '#lib/features/media/library-api.ts';
import { ADA, BEN } from '../drafts/fake-services.ts';
import { createMedia, FakeMediaServer, fakePreviews, mediaId } from './fake-media.ts';
import { SEARCH_DELAY_MS } from './media-listing.svelte.ts';
import { StudioMedia } from './studio-media.svelte.ts';

function open(server: FakeMediaServer) {
	return new StudioMedia({
		api: server,
		loadCredentials: server.loadCredentials,
		readOwner: () => ADA,
		listDocumentMedia: () => [],
		previews: fakePreviews
	});
}

function listNumbers(media: readonly LibraryMedia[]) {
	return media.map(({ id }) => Number(id.slice(-3)));
}

function withDescription(description: string) {
	return { attribution: { ...createMedia(0).attribution, description } };
}

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

describe('MediaListing', () => {
	it('loads further pages without repeating media', async () => {
		const server = new FakeMediaServer();
		for (const number of [1, 2, 3]) server.add(createMedia(number));
		const { own } = open(server);

		await own.reload();
		expect(listNumbers(own.media)).toEqual([1, 2]);
		expect(own.hasMore).toBe(true);
		await own.loadMore();

		expect(listNumbers(own.media)).toEqual([1, 2, 3]);
		expect(own.hasMore).toBe(false);
	});

	it('lists only published media in the public library', async () => {
		const server = new FakeMediaServer();
		server.add(createMedia(1));
		server.add(createMedia(2, { visibility: 'public' }), BEN.id);
		const { shared } = open(server);
		await shared.reload();
		expect(listNumbers(shared.media)).toEqual([2]);
	});

	it('searches once typing has paused and applies filters at once', async () => {
		const server = new FakeMediaServer();
		server.add(createMedia(1, withDescription('granite')));
		server.add(createMedia(2, { ...withDescription('basalt'), visibility: 'public' }));
		const { own } = open(server);
		await own.reload();

		own.search = 'gra';
		own.search = 'granite';
		await vi.advanceTimersByTimeAsync(SEARCH_DELAY_MS);
		expect(listNumbers(own.media)).toEqual([1]);
		expect(server.count('listOwn')).toBe(2);

		own.search = '';
		own.filter = 'published';
		await vi.advanceTimersByTimeAsync(SEARCH_DELAY_MS);
		expect(listNumbers(own.media)).toEqual([2]);
		expect(own.narrowed).toBe(true);
	});

	it('drops the answer of an earlier search', async () => {
		const server = new FakeMediaServer();
		server.add(createMedia(1));
		server.add(createMedia(2, { status: 'failed' }));
		const { own } = open(server);
		let release = () => {};
		server.interrupt('listOwn', new Promise<void>((resolve) => (release = resolve)));

		const first = own.reload();
		own.filter = 'failed';
		await vi.advanceTimersByTimeAsync(0);
		release();
		await first;

		expect(listNumbers(own.media)).toEqual([2]);
		expect(own.phase).toBe('ready');
	});

	it('hides own media after the account changed', async () => {
		const server = new FakeMediaServer();
		server.add(createMedia(1), BEN.id);
		const media = open(server);
		server.account = BEN;
		await media.own.reload();

		expect(media.own.media).toEqual([]);
		expect(media.own.phase).toBe('failed');
		expect(media.access.state).toBe('other-account');
	});

	it('loads own media again once the owner is back', async () => {
		const server = new FakeMediaServer();
		server.add(createMedia(1));
		const media = open(server);
		server.account = null;
		await media.own.reload();
		expect(media.access.state).toBe('signed-out');

		server.account = ADA;
		await media.revalidate();
		expect(media.access.state).toBe('open');
		expect(listNumbers(media.own.media)).toEqual([1]);
	});

	it('removes deleted media and shows changes from the store', async () => {
		const server = new FakeMediaServer();
		server.add(createMedia(1));
		server.add(createMedia(2));
		const { own, store } = open(server);
		await own.reload();

		await store.delete(mediaId(1));
		await store.release(mediaId(2));

		expect(listNumbers(own.media)).toEqual([2]);
		expect(own.media[0].releasedAt).not.toBeNull();
	});
});
