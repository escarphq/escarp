// SPDX-License-Identifier: AGPL-3.0-only

import type { Component } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import { closePage, openPage, signInTestAccount } from '#lib/testing/page-harness.ts';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import { resolveColumnGrid } from '#lib/features/documents/layout.ts';
import { FakeDraftServer, FakeLeases, FakeLocalDrafts } from '../drafts/fake-services.ts';
import { createNewDocument } from '../drafts/new-document.ts';
import { openDocument } from '../drafts/open-document.ts';
import { setStudioSession, StudioSession } from '../session/studio-session.svelte.ts';
import StudioShell from '../shell/StudioShell.svelte';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

const WINDOW_WIDTH = 1400;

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

function readGrid() {
	const { document } = session.editor;
	return resolveColumnGrid(document.nodes[document.root], 'wide');
}

beforeEach(async () => {
	localStorage.clear();
	signInTestAccount();
	await openShell();
});

afterEach(async () => {
	await closePage();
	localStorage.clear();
});

describe('column grid', () => {
	it('adds, changes and hides the column grid of the canvas', async () => {
		await page.getByRole('tab', { name: 'Document' }).click();
		await page.getByRole('button', { name: 'Add column grid' }).click();
		expect(readGrid()).toEqual({ count: 12, gutter: 24, margin: 48 });
		await expect.poll(() => document.querySelectorAll('.columns .column').length).toBe(12);

		const count = page.getByRole('textbox', { name: 'Columns' });
		await count.fill('6');
		await userEvent.keyboard('{Enter}');
		await expect.poll(() => readGrid()?.count).toBe(6);
		await expect.poll(() => document.querySelectorAll('.columns .column').length).toBe(6);

		session.editor.columnGridVisible = false;
		await expect.poll(() => document.querySelectorAll('.columns .column').length).toBe(0);
		session.editor.columnGridVisible = true;

		await page.getByRole('button', { name: 'Remove column grid' }).click();
		expect(readGrid()).toBeUndefined();
		session.editor.store.undo();
		expect(readGrid()?.count).toBe(6);
	});
});
