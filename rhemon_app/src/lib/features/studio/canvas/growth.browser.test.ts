// SPDX-License-Identifier: AGPL-3.0-only

import type { Component } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page } from 'vitest/browser';
import { closePage, openPage, signInTestAccount } from '#lib/testing/page-harness.ts';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import { insertNode } from '#lib/features/documents/operations.ts';
import type { DocumentNode, Frame, Frames } from '#lib/features/documents/types.ts';
import { FakeDraftServer, FakeLeases, FakeLocalDrafts } from '../drafts/fake-services.ts';
import { createNewDocument } from '../drafts/new-document.ts';
import { openDocument } from '../drafts/open-document.ts';
import { setStudioSession, StudioSession } from '../session/studio-session.svelte.ts';
import StudioShell from '../shell/StudioShell.svelte';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

const WINDOW_WIDTH = 1400;
const STORY_FRAME: Frame = { x: 100, y: 300, width: 300, height: 60, z: 5 };
const BELOW_FRAME: Frame = { x: 100, y: 380, width: 300, height: 80, z: 6 };
const LONG_TEXT = 'The quarry was cut into the granite ridge above the river. '.repeat(12);

let session: StudioSession;

async function openShell() {
	const server = new FakeDraftServer();
	const services = {
		api: server,
		profileDocuments: server.profileDocuments,
		local: new FakeLocalDrafts(),
		lease: new FakeLeases().open(),
		writer: 'writer',
		createDocument: () => createNewDocument(generateUuidV7, 'article')
	};
	const result = await openDocument({ kind: 'new', id: 'new-1' }, services, false);
	if (result.kind !== 'ready') throw new Error(`Opening ended with ${result.kind}`);
	const ShellInStudio: Component = (internals) => {
		session = new StudioSession({
			opening: result.opening,
			services,
			onBound: () => undefined,
			onSignedIn: () => undefined,
			reopen: () => undefined,
			reloadAfterRedaction: () => undefined
		});
		setStudioSession(session);
		return StudioShell(internals, {});
	};
	await openPage(WINDOW_WIDTH, ShellInStudio, {});
}

function placeNodes() {
	const { editor } = session;
	const root = editor.document.root;
	const count = (editor.document.nodes[root].children as string[]).length;
	const story: DocumentNode = {
		type: 'text',
		blocks: [
			{ id: generateUuidV7(), type: 'paragraph', content: [{ type: 'text', text: LONG_TEXT }] }
		],
		frames: { wide: STORY_FRAME }
	};
	const below: DocumentNode = {
		type: 'shape',
		shape: 'rectangle',
		fill: '#336699',
		frames: { wide: BELOW_FRAME }
	};
	editor.store.commit({
		label: 'Place',
		operations: [
			insertNode(root, count, 'story', story),
			insertNode(root, count + 1, 'below', below)
		]
	});
}

function frameOf(id: string): Frame {
	return (session.editor.document.nodes[id].frames as Frames).wide!;
}

beforeEach(async () => {
	localStorage.clear();
	signInTestAccount();
	await openShell();
	placeNodes();
});

afterEach(async () => {
	await closePage();
	localStorage.clear();
});

describe('text that outgrows its frame', () => {
	it('is reported with the covered element and makes room below in one step', async () => {
		await document.fonts.ready;
		await vi.waitFor(() => expect(session.editor.growth.map(({ id }) => id)).toEqual(['story']));
		expect(session.editor.growth[0].covered).toEqual(['below']);

		session.editor.selection.replace(['story']);
		await expect
			.element(page.getByText(/has grown beyond its frame and covers elements below it: 1/))
			.toBeVisible();
		await page.getByRole('button', { name: 'Make room below' }).click();

		const story = frameOf('story');
		const below = frameOf('below');
		const gap = BELOW_FRAME.y - (STORY_FRAME.y + STORY_FRAME.height);
		expect(story).toEqual({ ...STORY_FRAME, height: story.height });
		expect(story.height).toBeGreaterThan(STORY_FRAME.height);
		expect(below).toEqual({ ...BELOW_FRAME, y: story.y + story.height + gap });
		await vi.waitFor(() => expect(session.editor.growth).toEqual([]));
		expect(page.getByText(/has grown beyond its frame/).query()).toBeNull();

		session.editor.store.undo();
		expect(frameOf('story')).toEqual(STORY_FRAME);
		expect(frameOf('below')).toEqual(BELOW_FRAME);
	});
});
