// SPDX-License-Identifier: AGPL-3.0-only

import { mount, unmount, type Component } from 'svelte';
import { afterEach, describe, expect, it } from 'vitest';
import { page } from 'vitest/browser';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import type { SyncPause } from '../drafts/draft-sync.svelte.ts';
import { FakeDraftServer, FakeLeases, FakeLocalDrafts } from '../drafts/fake-services.ts';
import { createNewDocument } from '../drafts/new-document.ts';
import { openDocument } from '../drafts/open-document.ts';
import { setStudioSession, StudioSession } from '../session/studio-session.svelte.ts';
import DraftDecisionDialog from './DraftDecisionDialog.svelte';

let mounted: Record<string, unknown> | undefined;

async function showPause(pause: SyncPause) {
	const services = {
		api: new FakeDraftServer(),
		profileDocuments: new FakeDraftServer().profileDocuments,
		local: new FakeLocalDrafts(),
		lease: new FakeLeases().open(),
		writer: 'writer',
		createDocument: () => createNewDocument(generateUuidV7, 'article')
	};
	const result = await openDocument({ kind: 'new', id: 'new-1' }, services, false);
	if (result.kind !== 'ready') throw new Error(`Opening ended with ${result.kind}`);
	const { opening } = result;
	const DialogInStudio: Component = (internals) => {
		setStudioSession(
			new StudioSession({
				opening: { ...opening, start: { ...opening.start, pause } },
				services,
				onBound: () => undefined,
				onSignedIn: () => undefined,
				reopen: () => undefined,
				reloadAfterRedaction: () => undefined
			})
		);
		return DraftDecisionDialog(internals, { pause });
	};
	mounted = mount(DialogInStudio, { target: document.body, context: new Map() });
}

afterEach(async () => {
	if (mounted) await unmount(mounted);
	mounted = undefined;
});

describe('draft decision after a redaction', () => {
	it('announces the reload and offers no way to keep local changes', async () => {
		await showPause({ kind: 'redacted', final: false });
		await expect.element(page.getByText(/Content of this document was removed/)).toBeVisible();
		await expect.element(page.getByText(/is opening the current version/)).toBeVisible();
		expect(page.getByRole('button', { name: 'Keep my version' }).elements()).toHaveLength(0);
	});

	it('explains that Studio stopped after a second rejection', async () => {
		await showPause({ kind: 'redacted', final: true });
		await expect.element(page.getByText(/rejected this version again/)).toBeVisible();
		expect(page.getByRole('button', { name: 'Keep my version' }).elements()).toHaveLength(0);
	});
});
