// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { LibraryMedia } from '#lib/features/media/library-api.ts';
import type { Account } from '#lib/features/auth/api.ts';
import { ADA, BEN, failWith } from '../drafts/fake-services.ts';
import { CanvasUploads } from './canvas-uploads.svelte.ts';
import { createFile, createMedia, FakeMediaServer, fakePreviews, mediaId } from './fake-media.ts';
import { UPLOAD_RETRY_DELAY_MS } from './media-uploads.svelte.ts';
import { StudioMedia } from './studio-media.svelte.ts';

const FIRST_UPLOAD = mediaId(100);

function open(server: FakeMediaServer, owner: Account | null = ADA) {
	return new StudioMedia({
		api: server,
		loadCredentials: server.loadCredentials,
		readOwner: () => owner,
		listDocumentMedia: () => [],
		previews: fakePreviews
	});
}

async function settle(milliseconds = 0) {
	await vi.advanceTimersByTimeAsync(milliseconds);
}

function finishProcessing(server: FakeMediaServer, number = 100) {
	server.change(mediaId(number), createMedia(number));
}

beforeEach(() => vi.useFakeTimers());
afterEach(() => {
	vi.useRealTimers();
	fakePreviews.active.clear();
});

describe('MediaUploads', () => {
	it('hands over an image only after the server has processed it', async () => {
		const server = new FakeMediaServer();
		const { uploads, own } = open(server);
		const ready: LibraryMedia[] = [];

		const upload = uploads.add(createFile(), { onReady: (media) => ready.push(media) });
		expect(upload.phase).toBe('sending');
		await settle();
		expect(upload.phase).toBe('processing');
		expect(own.media.map(({ id }) => id)).toEqual([FIRST_UPLOAD]);
		expect(ready).toEqual([]);

		finishProcessing(server);
		await settle(5000);
		expect(ready.map(({ status }) => status)).toEqual(['ready']);
		expect(uploads.all).toEqual([]);
		expect(fakePreviews.active.size).toBe(0);
	});

	it('refuses other file types without a request', () => {
		const server = new FakeMediaServer();
		const { uploads } = open(server);
		const upload = uploads.add(createFile('clip.gif', 'image/gif'));

		expect(upload.problem).toEqual({ kind: 'unsupported-type' });
		expect(upload.retryable).toBe(false);
		expect(server.calls).toEqual([]);
	});

	it('reports a failed processing and never hands over the image', async () => {
		const server = new FakeMediaServer();
		const { uploads } = open(server);
		const onReady = vi.fn();
		const upload = uploads.add(createFile(), { onReady });
		await settle();
		server.change(FIRST_UPLOAD, { status: 'failed', failure: 'image_too_large' });
		await settle(5000);

		expect(upload.phase).toBe('failed');
		expect(upload.problem).toMatchObject({ kind: 'not-processed' });
		expect(onReady).not.toHaveBeenCalled();
	});

	it('cancels an upload and ignores its late answer', async () => {
		const server = new FakeMediaServer();
		const { uploads } = open(server);
		const onReady = vi.fn();
		const upload = uploads.add(createFile(), { onReady });
		uploads.dismiss(upload);
		await settle(5000);

		expect(upload.abort.signal.aborted).toBe(true);
		expect(uploads.all).toEqual([]);
		expect(onReady).not.toHaveBeenCalled();
	});

	it('sends at most two files at once, in the order they were added', async () => {
		const server = new FakeMediaServer();
		const { uploads } = open(server);
		let release = () => {};
		const gate = new Promise<void>((resolve) => (release = resolve));
		server.interrupt('upload', gate, gate);
		const added = ['a.png', 'b.png', 'c.png'].map((name) => uploads.add(createFile(name)));
		await settle();
		expect(added.map(({ phase }) => phase)).toEqual(['sending', 'sending', 'waiting']);

		release();
		await settle();
		expect(added.map(({ phase }) => phase)).toEqual(['processing', 'processing', 'processing']);
	});

	it('waits and tries again when the server is busy', async () => {
		const server = new FakeMediaServer();
		const { uploads } = open(server);
		server.interrupt('upload', failWith(429, 'rate_limited', undefined, 10));
		const upload = uploads.add(createFile());
		await settle(UPLOAD_RETRY_DELAY_MS);
		expect(upload.phase).toBe('waiting');
		await settle(7000);
		expect(upload.phase).toBe('processing');
	});

	it('leaves the decision to retry an interrupted upload to the user', async () => {
		const server = new FakeMediaServer();
		const { uploads } = open(server);
		server.interrupt('upload', { kind: 'unreachable' });
		const upload = uploads.add(createFile());
		await settle(60_000);
		expect(server.count('upload')).toBe(1);
		expect(server.count('listOwn')).toBe(1);
		expect(upload.retryable).toBe(true);

		uploads.retry(upload);
		await settle();
		expect(upload.phase).toBe('processing');
	});

	it('keeps files waiting while signed out and continues after signing in', async () => {
		const server = new FakeMediaServer();
		server.account = null;
		const media = open(server);
		const upload = media.uploads.add(createFile());
		await settle();
		expect(upload.phase).toBe('waiting');
		expect(media.uploads.unfinished).toBe(true);

		server.account = ADA;
		await media.revalidate();
		await settle();
		expect(upload.phase).toBe('processing');
	});

	it('never uploads to another account', async () => {
		const server = new FakeMediaServer();
		const media = open(server);
		await media.access.identify();
		server.account = BEN;
		const upload = media.uploads.add(createFile());
		await settle();
		await media.revalidate();
		await settle();

		expect(upload.phase).toBe('waiting');
		expect(server.stored.size).toBe(0);
	});

	it('stops everything when Studio closes', async () => {
		const server = new FakeMediaServer();
		const media = open(server);
		const upload = media.uploads.add(createFile());
		await settle();
		media.dispose();
		const requests = server.calls.length;
		await settle(60_000);

		expect(upload.abort.signal.aborted).toBe(true);
		expect(fakePreviews.active.size).toBe(0);
		expect(server.calls).toHaveLength(requests);
	});
});

describe('CanvasUploads', () => {
	it('inserts every finished image at its own spot', async () => {
		const server = new FakeMediaServer();
		const media = open(server);
		const insert = vi.fn();
		const canvas = new CanvasUploads(media.uploads, insert);
		const center = { x: 100, y: 80 };
		const available = { width: 1200, height: Infinity };
		const spot = { containerId: 'article', breakpoint: 'wide' as const, center, available };

		canvas.add([createFile('a.png'), createFile('b.png')], spot);
		await settle();
		expect(canvas.pending.map(({ size }) => size)).toEqual([
			{ width: 800, height: 400 },
			{ width: 800, height: 400 }
		]);
		media.uploads.dismiss(canvas.pending[0].upload);
		finishProcessing(server, 100);
		finishProcessing(server, 101);
		await settle(5000);

		expect(insert).toHaveBeenCalledTimes(1);
		expect(insert.mock.calls[0][0]).toMatchObject({ id: mediaId(101) });
		expect(insert.mock.calls[0][1]).toEqual({ ...spot, center: { x: 124, y: 104 } });
		expect(canvas.pending).toEqual([]);
	});
});
