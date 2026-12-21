// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import { FakeDraftServer, FakeLeases, FakeLocalDrafts } from '../drafts/fake-services.ts';
import { createNewDocument } from '../drafts/new-document.ts';
import { openDocument } from '../drafts/open-document.ts';
import { FakeMediaServer } from '../media/fake-media.ts';
import { StudioSession } from './studio-session.svelte.ts';

async function openSession(): Promise<StudioSession> {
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
		mediaApi: new FakeMediaServer(),
		onBound: () => undefined,
		onSignedIn: () => undefined,
		reopen: () => undefined,
		reloadAfterRedaction: () => undefined
	});
}

describe('text tool', () => {
	it('places an empty text block where the author clicks and starts editing it', async () => {
		const session = await openSession();
		session.setTool('text');
		session.interaction.placer?.({ x: 120, y: 300 });

		const id = session.editor.textEdit?.id;
		expect(id).toBeDefined();
		const node = session.document.nodes[id!];
		expect(node).toMatchObject({ type: 'text', blocks: [{ type: 'paragraph', content: [] }] });
		expect(node.frames).toMatchObject({ wide: { x: 120, y: 300 } });
		expect(session.tool).toBe('select');
	});
});
