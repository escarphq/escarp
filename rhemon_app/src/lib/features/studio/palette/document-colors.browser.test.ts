// SPDX-License-Identifier: AGPL-3.0-only

import type { Component } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import { closePage, openPage, signInTestAccount } from '#lib/testing/page-harness.ts';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import { insertShape } from '../canvas/actions.ts';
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

function listFills(): unknown[] {
	return Object.values(session.editor.document.nodes)
		.filter((node) => node.type === 'shape')
		.map((node) => node.fill);
}

beforeEach(async () => {
	localStorage.clear();
	signInTestAccount();
	await openShell();
	insertShape(session.editor, 'rectangle', { x: 300, y: 300 });
	insertShape(session.editor, 'ellipse', { x: 700, y: 300 });
	session.editor.selection.clear();
});

afterEach(async () => {
	await closePage();
	localStorage.clear();
});

describe('document colors', () => {
	it('replaces a color in every element at once and undoes it in one step', async () => {
		const [fill] = listFills();
		await page.getByRole('tab', { name: 'Document' }).click();
		const swatch = page.getByRole('button', { name: /, uses: 2$/ });
		await expect.element(swatch).toBeVisible();
		await swatch.click();
		await expect.element(swatch).toHaveAttribute('aria-pressed', 'true');

		const hex = page.getByRole('textbox', { name: 'Replace with hex value' });
		await hex.fill('0055AA');
		await userEvent.keyboard('{Enter}');

		expect(listFills()).toEqual(['#0055aa', '#0055aa']);
		await expect.element(page.getByRole('button', { name: '0055AA, uses: 2' })).toBeVisible();
		session.editor.store.undo();
		expect(listFills()).toEqual([fill, fill]);
	});
});
