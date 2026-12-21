// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import { FakeDraftServer, FakeLeases, FakeLocalDrafts } from '../drafts/fake-services.ts';
import { createNewDocument } from '../drafts/new-document.ts';
import { openDocument } from '../drafts/open-document.ts';
import { createFile, createMedia, FakeMediaServer, mediaId } from '../media/fake-media.ts';
import { StudioSession } from './studio-session.svelte.ts';

const UPLOAD_PROCESSING_MS = 5000;

async function openSession(media: FakeMediaServer): Promise<StudioSession> {
	const draftServer = new FakeDraftServer();
	const services = {
		api: draftServer,
		profileDocuments: draftServer.profileDocuments,
		local: new FakeLocalDrafts(),
		lease: new FakeLeases().open(),
		writer: 'writer',
		createDocument: () => createNewDocument(generateUuidV7, 'article')
	};
	const result = await openDocument({ kind: 'new', id: 'new-1' }, services, false);
	if (result.kind !== 'ready') throw new Error(`Opening ended with ${result.kind}`);
	return new StudioSession({
		opening: result.opening,
		services,
		mediaApi: media,
		onBound: () => undefined,
		onSignedIn: () => undefined,
		reopen: () => undefined,
		reloadAfterRedaction: () => undefined
	});
}

async function finishUpload(session: StudioSession, media: FakeMediaServer) {
	session.canvasUploads.add([createFile()], session.document.root);
	await vi.advanceTimersByTimeAsync(0);
	media.change(mediaId(100), createMedia(100));
	await vi.advanceTimersByTimeAsync(UPLOAD_PROCESSING_MS);
}

function countFigures(session: StudioSession): number {
	return Object.values(session.document.nodes).filter(({ type }) => type === 'figure').length;
}

class UnloadableImage {
	onerror: (() => void) | undefined;
	set src(_url: string) {
		queueMicrotask(() => this.onerror?.());
	}
}

beforeEach(() => {
	vi.useFakeTimers();
	vi.stubGlobal('Image', UnloadableImage);
});
afterEach(() => {
	vi.useRealTimers();
	vi.unstubAllGlobals();
});

describe('inserting finished uploads', () => {
	it('places the image on the canvas', async () => {
		const media = new FakeMediaServer();
		const session = await openSession(media);

		await finishUpload(session, media);

		expect(countFigures(session)).toBe(1);
		expect(session.uploadNotice).toBeUndefined();
	});

	it('keeps the image in the library once publishing has started', async () => {
		const media = new FakeMediaServer();
		const session = await openSession(media);
		session.publishing = true;

		await finishUpload(session, media);

		expect(countFigures(session)).toBe(0);
		expect(session.uploadNotice).toContain('media library');
	});

	it('keeps the image in the library after the session finished', async () => {
		const media = new FakeMediaServer();
		const session = await openSession(media);
		session.finished = true;

		await finishUpload(session, media);

		expect(countFigures(session)).toBe(0);
		expect(session.uploadNotice).toContain('media library');
	});
});
