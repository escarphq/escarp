// SPDX-License-Identifier: AGPL-3.0-only

import { mount, unmount, type Component } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page } from 'vitest/browser';
import { goto } from '$app/navigation';
import type { PublishedArticle } from '#lib/features/articles/api.ts';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import { failWith, FakeDraftServer, FakeLeases, FakeLocalDrafts } from '../drafts/fake-services.ts';
import { createNewDocument } from '../drafts/new-document.ts';
import { openDocument, type NewTranslation, type StudioOpening } from '../drafts/open-document.ts';
import { setStudioSession, StudioSession } from '../session/studio-session.svelte.ts';
import PublishDialog from './PublishDialog.svelte';

vi.mock('$app/navigation', () => ({ goto: vi.fn(() => Promise.resolve()) }));

const address = page.getByLabelText('Address');
const language = page.getByRole('combobox', { name: 'Language' });
const textKind = page.getByRole('combobox', { name: 'Text type' });
const publish = page.getByRole('button', { name: 'Publish' });
const fetchMock = vi.fn<typeof fetch>();

let server: FakeDraftServer;
let mounted: Record<string, unknown> | undefined;
let studioSession: StudioSession | undefined;

function createServices() {
	return {
		api: server,
		profileDocuments: server.profileDocuments,
		local: new FakeLocalDrafts(),
		lease: new FakeLeases().open(),
		writer: 'writer',
		createDocument: () => createNewDocument(generateUuidV7, 'article')
	};
}

async function openNewArticle(translation?: NewTranslation) {
	const services = createServices();
	const result = await openDocument({ kind: 'new', id: 'new-1', translation }, services, false);
	if (result.kind !== 'ready') throw new Error(`Opening ended with ${result.kind}`);
	return { opening: result.opening, services };
}

function mountDialog(
	opening: StudioOpening,
	services: Awaited<ReturnType<typeof openNewArticle>>['services']
) {
	const DialogInStudio: Component = (internals) => {
		studioSession = new StudioSession({
			opening,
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
		await vi.waitFor(() =>
			expect(goto).toHaveBeenCalledExactlyOnceWith('/articles/de/basalt', { invalidateAll: true })
		);
		expect(fetchMock).toHaveBeenCalledWith(
			'/api/v1/articles/de%3Abasalt',
			expect.objectContaining({ cache: 'reload' })
		);
	});

	it('publishes with the article text type unless another one is chosen', async () => {
		await expect.element(textKind).toHaveValue('article');
		await address.fill('basalt');
		await language.selectOptions('de');
		await textKind.selectOptions('essay');
		await publish.click();
		await expect.element(page.getByRole('button', { name: 'View article' })).toBeVisible();
		expect(server.published).toHaveLength(1);
		expect(studioSession?.sync.target).toMatchObject({ kind: 'new', textKind: 'essay' });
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

describe('licence consent', () => {
	const consentBox = page.getByRole('checkbox', { name: /I agree that my contribution/ });
	const licence = { key: 'CC-BY-SA-4.0', termsVersion: '2026-12' };

	async function fillNewArticle() {
		await address.fill('basalt');
		await language.selectOptions('de');
	}

	it('blocks publishing until the licence is confirmed and then sends it', async () => {
		server.licenceConsent = { required: true, licence, reason: 'missing' };
		await fillNewArticle();
		await publish.click();
		await expect.element(consentBox).toBeVisible();
		await publish.click();
		await expect.element(page.getByText(/Confirm the license to publish\./)).toBeVisible();
		expect(server.published).toHaveLength(0);
		await vi.waitFor(() => expect(document.activeElement).toBe(consentBox.element()));
		await consentBox.click();
		await publish.click();
		await expect.element(page.getByRole('button', { name: 'View article' })).toBeVisible();
		expect(server.licences).toEqual([licence]);
	});

	it('shows the field when the server rejects a publication for missing consent', async () => {
		server.interrupt(
			'publish',
			failWith(409, 'licence_consent_required', {
				licence: { key: licence.key, terms_version: licence.termsVersion },
				reason: 'terms_changed'
			})
		);
		await fillNewArticle();
		await publish.click();
		await expect.element(consentBox).toBeVisible();
		await expect.element(page.getByText(/Confirm the license to publish\./)).toBeVisible();
		await consentBox.click();
		await publish.click();
		await expect.element(page.getByRole('button', { name: 'View article' })).toBeVisible();
		expect(server.published).toHaveLength(1);
	});

	it('shows no field when no consent is required', async () => {
		await fillNewArticle();
		await publish.click();
		await expect.element(page.getByRole('button', { name: 'View article' })).toBeVisible();
		expect(server.licences).toEqual([undefined]);
	});

	it('asks again with the new terms after the terms changed since the confirmation', async () => {
		const changed = { key: licence.key, termsVersion: '2027-01' };
		server.licenceConsent = { required: true, licence, reason: 'missing' };
		await fillNewArticle();
		await publish.click();
		await expect.element(consentBox).not.toBeChecked();
		await consentBox.click();
		server.licenceConsent = { required: true, licence: changed, reason: 'terms_changed' };
		await publish.click();
		await expect.element(page.getByText(/The license terms have changed/)).toBeVisible();
		await expect.element(consentBox).not.toBeChecked();
		expect(server.published).toHaveLength(0);
		await consentBox.click();
		await publish.click();
		await expect.element(page.getByRole('button', { name: 'View article' })).toBeVisible();
		expect(server.licences).toEqual([licence, changed]);
	});

	it('sends one publication when the button is submitted twice in a row', async () => {
		server.licenceConsent = { required: true, licence, reason: 'missing' };
		await fillNewArticle();
		await publish.click();
		await consentBox.click();
		const form = document.querySelector('form') as HTMLFormElement;
		form.requestSubmit();
		form.requestSubmit();
		await expect.element(page.getByRole('button', { name: 'View article' })).toBeVisible();
		expect(server.published).toHaveLength(1);
		expect(server.licences).toEqual([licence]);
	});

	it('closes the dialog without publishing when the session has expired', async () => {
		server.licenceConsent = { required: true, licence, reason: 'missing' };
		await fillNewArticle();
		await publish.click();
		await consentBox.click();
		server.account = null;
		await publish.click();
		await vi.waitFor(() => expect(studioSession?.draftDecisionOpen).toBe(true));
		expect(server.published).toHaveLength(0);
		expect(studioSession?.sync.licenceConsent?.required).toBe(true);
	});
});

describe('licence consent of an existing article', () => {
	const consentBox = page.getByRole('checkbox', { name: /I agree that my contribution/ });
	const licence = { key: 'CC-BY-SA-4.0', termsVersion: '2026-12' };

	async function openExistingArticle() {
		if (mounted) await unmount(mounted);
		mounted = undefined;
		const article: PublishedArticle = {
			id: 'article-1',
			slug: 'granite',
			language: 'en',
			title: 'Granite',
			redactionGeneration: 0,
			translationSource: null,
			revision: {
				id: 'revision-1',
				parentId: null,
				author: null,
				summary: '',
				createdAt: '2026-12-18T12:00:00Z'
			},
			document: createNewDocument(generateUuidV7, 'article')
		};
		const services = createServices();
		const result = await openDocument({ kind: 'article', article }, services, false);
		if (result.kind !== 'ready') throw new Error(`Opening ended with ${result.kind}`);
		mountDialog(result.opening, services);
		studioSession?.renameTitle('Granite');
	}

	it('shows no field and sends no licence when the consent already exists', async () => {
		fetchMock.mockResolvedValue(
			Response.json({
				required: false,
				licence: { key: licence.key, terms_version: licence.termsVersion }
			})
		);
		await openExistingArticle();
		await vi.waitFor(() => expect(studioSession?.sync.licenceConsent?.required).toBe(false));
		await expect.element(consentBox).not.toBeInTheDocument();
		await publish.click();
		await expect.element(page.getByRole('button', { name: 'View article' })).toBeVisible();
		expect(server.licences).toEqual([undefined]);
	});

	it('works when the consent status cannot be loaded and learns it from the server', async () => {
		fetchMock.mockResolvedValue(new Response(null, { status: 503 }));
		await openExistingArticle();
		server.interrupt(
			'publish',
			failWith(409, 'licence_consent_required', {
				licence: { key: licence.key, terms_version: licence.termsVersion },
				reason: 'missing'
			})
		);
		await publish.click();
		await expect.element(consentBox).toBeVisible();
		await expect.element(consentBox).not.toBeChecked();
		await consentBox.click();
		await publish.click();
		await expect.element(page.getByRole('button', { name: 'View article' })).toBeVisible();
		expect(server.licences).toEqual([licence]);
	});
});

describe('publish dialog accessibility', () => {
	it('says next to the button that publishing is public immediately', async () => {
		await expect
			.element(publish)
			.toHaveAccessibleDescription(
				'Publishing makes this article public immediately. Everyone can read it.'
			);
	});

	it('announces and focuses the result of publishing', async () => {
		await address.fill('basalt');
		await language.selectOptions('de');
		await publish.click();
		const published = page.getByRole('status').filter({ hasText: 'is published' });
		await expect.element(published).toHaveFocus();
	});

	it('moves focus to the problem when the server rejects the document', async () => {
		server.interrupt('publish', failWith(400, 'invalid_text'));
		await address.fill('basalt');
		await language.selectOptions('de');
		await publish.click();
		await expect.element(page.getByRole('alert')).toHaveFocus();
	});
});

describe('publishing a translation', () => {
	const EXISTING_GERMAN_ARTICLE = 'article-9';

	beforeEach(async () => {
		if (mounted) await unmount(mounted);
		mounted = undefined;
		server = new FakeDraftServer();
		server.versions.set('de', EXISTING_GERMAN_ARTICLE);
		const original: PublishedArticle = {
			id: 'article-1',
			slug: 'granite',
			language: 'en',
			title: 'Granite',
			redactionGeneration: 0,
			translationSource: null,
			revision: {
				id: 'revision-1',
				parentId: null,
				author: null,
				summary: '',
				createdAt: '2026-12-18T12:00:00Z'
			},
			document: createNewDocument(generateUuidV7, 'article')
		};
		const { opening, services } = await openNewArticle({ original, language: 'de' });
		mountDialog(opening, services);
		studioSession?.renameTitle('Granit');
	});

	it('links the existing version and keeps the draft', async () => {
		await address.fill('granit');
		await publish.click();
		const existing = page.getByRole('link', { name: 'German' });
		await expect.element(existing).toHaveAttribute('href', '/articles/article-9');
		await expect.element(existing).toHaveAttribute('target', '_blank');
		await expect
			.element(page.getByRole('alert'))
			.toMatchTextContent(/Nothing was published and your draft is unchanged\./);
		await expect.element(language).toHaveValue('de');
		await expect
			.element(language)
			.toHaveAccessibleDescription('The article already has a version in this language.');
		expect(server.published).toHaveLength(0);
		expect(server.drafts.size).toBe(1);
		expect(server.only().draft.translationSource).toEqual({
			articleId: 'article-1',
			revisionId: 'revision-1'
		});
		expect(goto).not.toHaveBeenCalled();
	});

	it('publishes after choosing another language', async () => {
		await address.fill('granit');
		await publish.click();
		await expect.element(page.getByRole('link', { name: 'German' })).toBeVisible();
		await language.selectOptions('fr');
		await expect.element(page.getByRole('link', { name: 'German' })).not.toBeInTheDocument();
		await publish.click();
		await expect.element(page.getByRole('button', { name: 'View article' })).toBeVisible();
		expect(server.published).toHaveLength(1);
		expect(server.drafts.size).toBe(0);
		expect(server.versions.get('fr')).toBeDefined();
		expect(server.versions.get('de')).toBe(EXISTING_GERMAN_ARTICLE);
	});
});
