// SPDX-License-Identifier: AGPL-3.0-only

import { mount, unmount, type Component } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page } from 'vitest/browser';
import { goto } from '$app/navigation';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import { failWith, FakeDraftServer, FakeLeases, FakeLocalDrafts } from '../drafts/fake-services.ts';
import { createNewDocument } from '../drafts/new-document.ts';
import { openDocument, type StudioOpening } from '../drafts/open-document.ts';
import { setStudioSession, StudioSession } from '../session/studio-session.svelte.ts';
import PublishDialog from './PublishDialog.svelte';

vi.mock('$app/navigation', () => ({ goto: vi.fn(() => Promise.resolve()) }));

const address = page.getByLabelText('Address');
const language = page.getByRole('combobox');
const publish = page.getByRole('button', { name: 'Publish' });
const fetchMock = vi.fn<typeof fetch>();

let server: FakeDraftServer;
let mounted: Record<string, unknown> | undefined;

async function openNewArticle() {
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
	return { opening: result.opening, services };
}

function mountDialog(
	opening: StudioOpening,
	services: Awaited<ReturnType<typeof openNewArticle>>['services']
) {
	const DialogInStudio: Component = (internals) => {
		setStudioSession(
			new StudioSession({
				opening,
				services,
				onBound: () => undefined,
				onSignedIn: () => undefined,
				reopen: () => undefined
			})
		);
		return PublishDialog(internals, {});
	};
	mounted = mount(DialogInStudio, { target: document.body, context: new Map() });
}

beforeEach(async () => {
	vi.mocked(goto).mockClear();
	fetchMock.mockReset().mockResolvedValue(new Response(null, { status: 404 }));
	vi.stubGlobal('fetch', fetchMock);
	server = new FakeDraftServer();
	const { opening, services } = await openNewArticle();
	mountDialog(opening, services);
});

afterEach(async () => {
	if (mounted) await unmount(mounted);
	mounted = undefined;
	vi.unstubAllGlobals();
});

describe('publishing a new article', () => {
	it('requires a language and keeps what was entered', async () => {
		await address.fill('basalt');
		await publish.click();
		await expect.element(language).toHaveAttribute('aria-invalid', 'true');
		await expect
			.element(page.getByText('Choose the language the article is written in.'))
			.toBeVisible();
		await expect.element(address).toHaveValue('basalt');
		expect(server.count('publish')).toBe(0);
		expect(server.published).toHaveLength(0);
	});

	it('shows the full address with its language and continues there', async () => {
		await address.fill('basalt');
		await language.selectOptions('de');
		const url = new URL('/articles/de/basalt', location.href).href;
		await expect.element(address).toHaveAccessibleDescription(`The article appears at ${url}`);
		await publish.click();
		await page.getByRole('button', { name: 'View article' }).click();
		await vi.waitFor(() => expect(goto).toHaveBeenCalledExactlyOnceWith('/articles/de/basalt'));
		expect(fetchMock).toHaveBeenCalledWith('/api/v1/articles/de%3Abasalt', expect.anything());
	});

	it('shows a taken address next to the field and accepts another one', async () => {
		server.interrupt('publish', failWith(409, 'slug_taken'));
		await address.fill('basalt');
		await language.selectOptions('de');
		await publish.click();
		await expect
			.element(address)
			.toHaveAccessibleDescription(
				'Another article in this language uses this address or used it before.'
			);
		await expect.element(language).toHaveValue('de');
		await address.fill('basalt-rock');
		await publish.click();
		await expect.element(page.getByRole('button', { name: 'View article' })).toBeVisible();
		expect(server.published).toHaveLength(1);
	});
});
