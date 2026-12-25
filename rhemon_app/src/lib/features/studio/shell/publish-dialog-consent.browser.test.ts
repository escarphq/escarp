// SPDX-License-Identifier: AGPL-3.0-only

import { mount, unmount, type Component } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page } from 'vitest/browser';
import type { PublishedArticle } from '#lib/features/articles/api.ts';
import type { LicenceConsentState } from '#lib/features/articles/licence.ts';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import granite from '#lib/fixtures/documents/granite.json';
import { FakeDraftServer, FakeLeases, FakeLocalDrafts } from '../drafts/fake-services.ts';
import { createNewDocument, type DocumentType } from '../drafts/new-document.ts';
import { openDocument, type StudioTarget } from '../drafts/open-document.ts';
import { setStudioSession, StudioSession } from '../session/studio-session.svelte.ts';
import PublishDialog from './PublishDialog.svelte';

vi.mock('$app/navigation', () => ({ goto: vi.fn(() => Promise.resolve()) }));

const licence = { key: 'CC-BY-SA-4.0', termsVersion: '2026-12' };
const required: LicenceConsentState = { required: true, licence, reason: 'missing' };
const confirmed: LicenceConsentState = { required: false, licence, reason: null };
const ORIGINAL: PublishedArticle = {
	id: 'article-1',
	slug: 'granite',
	language: 'en',
	title: 'Granite',
	revision: {
		id: 'revision-1',
		parentId: null,
		author: null,
		summary: '',
		createdAt: '2026-12-18T10:00:00Z'
	},
	document: granite,
	redactionGeneration: 0,
	translationSource: null
};

const publish = page.getByRole('button', { name: 'Publish' });
const profileBox = page.getByRole('checkbox', {
	name: /I agree that the content of my profile page/
});
const translationBox = page.getByRole('checkbox', { name: /I agree that my translation/ });
const fetchMock = vi.fn<typeof fetch>();

let server: FakeDraftServer;
let mounted: Record<string, unknown> | undefined;
let studioSession: StudioSession | undefined;

async function mountDialogFor(target: StudioTarget) {
	const services = {
		api: server,
		profileDocuments: server.profileDocuments,
		local: new FakeLocalDrafts(),
		lease: new FakeLeases().open(),
		writer: 'writer',
		createDocument: (type: DocumentType) => createNewDocument(generateUuidV7, type)
	};
	const result = await openDocument(target, services, false);
	if (result.kind !== 'ready') throw new Error(`Opening ended with ${result.kind}`);
	const DialogInStudio: Component = (internals) => {
		studioSession = new StudioSession({
			opening: result.opening,
			services,
			onBound: () => undefined,
			onSignedIn: () => undefined,
			reopen: () => undefined,
			reloadAfterRedaction: () => undefined
		});
		setStudioSession(studioSession);
		return PublishDialog(internals, {});
	};
	mounted = mount(DialogInStudio, { target: document.body, context: new Map() });
}

beforeEach(() => {
	fetchMock.mockReset().mockResolvedValue(new Response(null, { status: 404 }));
	vi.stubGlobal('fetch', fetchMock);
	server = new FakeDraftServer();
});

afterEach(async () => {
	if (mounted) await unmount(mounted);
	mounted = undefined;
	vi.unstubAllGlobals();
});

describe('licence consent for profile pages', () => {
	it('asks before the first publication and sends the confirmed licence', async () => {
		server.licenceConsent = required;
		await mountDialogFor({ kind: 'profile' });
		studioSession?.renameTitle('About me');
		await expect.element(profileBox).toBeVisible();
		await publish.click();
		await expect.element(page.getByText(/Confirm the license to publish\./)).toBeVisible();
		expect(server.published).toHaveLength(0);
		await profileBox.click();
		await publish.click();
		await vi.waitFor(() => expect(server.published).toHaveLength(1));
		expect(server.licences).toEqual([licence]);
	});

	it('asks for nothing once the profile consent is confirmed', async () => {
		server.licenceConsent = confirmed;
		await mountDialogFor({ kind: 'profile' });
		studioSession?.renameTitle('About me');
		await expect.element(publish).toBeVisible();
		await expect.element(profileBox).not.toBeInTheDocument();
		await publish.click();
		await vi.waitFor(() => expect(server.published).toHaveLength(1));
		expect(server.licences).toEqual([undefined]);
	});
});

describe('licence consent for translations', () => {
	it('stays required although the source article is confirmed', async () => {
		server.licenceConsent = required;
		fetchMock.mockImplementation((input) =>
			Promise.resolve(
				String(input instanceof Request ? input.url : input).endsWith('/licence-consent')
					? Response.json({
							licence_consent: {
								required: false,
								licence: { key: licence.key, terms_version: licence.termsVersion }
							}
						})
					: new Response(null, { status: 404 })
			)
		);
		await mountDialogFor({
			kind: 'new',
			id: 'new-1',
			translation: { original: ORIGINAL, language: 'de' }
		});
		await page.getByLabelText('Address').fill('granit');
		await publish.click();
		await expect.element(translationBox).toBeVisible();
		expect(server.published).toHaveLength(0);
		await translationBox.click();
		await publish.click();
		await vi.waitFor(() => expect(server.published).toHaveLength(1));
		expect(server.licences).toEqual([licence]);
		expect(fetchMock).not.toHaveBeenCalledWith(
			expect.stringContaining('/articles/article-1/licence-consent'),
			expect.anything()
		);
	});
});
