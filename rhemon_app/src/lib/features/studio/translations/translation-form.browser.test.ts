// SPDX-License-Identifier: AGPL-3.0-only

import { mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import { CONTENT_LANGUAGES } from '#lib/features/documents/content-languages.ts';
import { createNewDocument } from '../drafts/new-document.ts';
import { ADA, FakeDraftServer, FakeLocalDrafts } from '../drafts/fake-services.ts';
import TranslationForm from './TranslationForm.svelte';

const ORIGINAL_ID = '0192f3a0-0000-7000-8000-000000000001';
const REVISION_ID = '0192f3a0-0000-7000-8000-0000000000a1';
const NEW_ARTICLE_PATH = '/studio/drafts/new';
const TRANSLATIONS_PATH = `/api/v1/articles/${ORIGINAL_ID}/translations`;
const ARTICLE_PATH = `/api/v1/articles/${ORIGINAL_ID}`;
const JSON_HEADERS = { 'Content-Type': 'application/json' };

interface Version {
	articleId: string;
	language: string;
}

const onopen = vi.fn<(path: string) => void>();
const onsetlanguage = vi.fn();
const oncancel = vi.fn();
const fetchMock = vi.fn<typeof fetch>();
const field = page.getByRole('combobox', { name: 'Translate into' });
const create = page.getByRole('button', { name: /^Create .*translation$/ });

let server: FakeDraftServer;
let mounted: Record<string, unknown> | undefined;
let articleLanguage: string;
let articleStatus: number;
let versions: Version[];

function answer(body: unknown, status = 200): Response {
	return new Response(JSON.stringify(body), { status, headers: JSON_HEADERS });
}

function describeArticle() {
	return {
		id: ORIGINAL_ID,
		slug: 'granite',
		language: articleLanguage,
		title: 'Granite',
		revision: {
			id: REVISION_ID,
			parent_id: null,
			author: null,
			summary: '',
			created_at: '2026-12-18T12:00:00Z'
		},
		document: createNewDocument(() => crypto.randomUUID(), 'article')
	};
}

function describeVersions() {
	return {
		group_id: versions.length > 0 ? 'group-1' : null,
		translations: [{ articleId: ORIGINAL_ID, language: articleLanguage }, ...versions].map(
			({ articleId, language }) => ({
				article_id: articleId,
				slug: 'granite',
				title: 'Granite',
				language
			})
		)
	};
}

function answerRequest(input: Parameters<typeof fetch>[0]): Response {
	const path = input instanceof Request ? input.url : input.toString();
	if (path === ARTICLE_PATH) {
		return articleStatus === 200 ? answer(describeArticle()) : answer({ error: {} }, articleStatus);
	}
	if (path === TRANSLATIONS_PATH) return answer(describeVersions());
	return new Response(null, { status: 404 });
}

function addVersions(...languages: string[]) {
	versions = languages.map((language, index) => ({
		articleId: `0192f3a0-0000-7000-8000-${String(index + 100).padStart(12, '0')}`,
		language
	}));
}

function storeDraft(
	id: string,
	options: { language?: string; title?: string; updatedAt?: string; translated?: boolean } = {}
) {
	const { language = 'de', title = 'Granit', updatedAt = '2026-12-18T11:00:00Z' } = options;
	const translated = options.translated ?? true;
	server.drafts.set(id, {
		owner: ADA.id,
		redactionGeneration: 0,
		document: createNewDocument(() => crypto.randomUUID(), 'article'),
		draft: {
			id,
			kind: 'article',
			version: 1,
			articleId: null,
			baseRevisionId: null,
			slug: null,
			language,
			translationSource: translated ? { articleId: ORIGINAL_ID, revisionId: REVISION_ID } : null,
			title,
			updatedAt
		}
	});
}

function mountForm(props: { initialLanguage?: string; hasUnsavedChanges?: boolean } = {}) {
	mounted = mount(TranslationForm, {
		target: document.body,
		props: {
			articleId: ORIGINAL_ID,
			services: { fetch: fetchMock, api: server, local: new FakeLocalDrafts() },
			onopen,
			onsetlanguage,
			oncancel,
			...props
		}
	});
}

async function chooseLanguage(search: string) {
	await field.fill(search);
	await userEvent.keyboard('{Enter}');
}

function readOpenedPath(): URL {
	expect(onopen).toHaveBeenCalledOnce();
	return new URL(onopen.mock.calls[0][0], location.href);
}

beforeEach(() => {
	onopen.mockReset();
	onsetlanguage.mockReset();
	oncancel.mockReset();
	articleLanguage = 'en';
	articleStatus = 200;
	versions = [];
	server = new FakeDraftServer();
	fetchMock.mockReset().mockImplementation((input) => Promise.resolve(answerRequest(input)));
});

afterEach(async () => {
	if (mounted) await unmount(mounted);
	mounted = undefined;
});

describe('starting a translation', () => {
	it('shows the original with its language', async () => {
		mountForm();
		await expect.element(page.getByText('Granite', { exact: true })).toBeVisible();
		await expect.element(page.getByText('Original article')).toBeVisible();
		await expect.element(page.getByText(/^English · Published version of/)).toBeVisible();
	});

	it('keeps the button disabled until a language is chosen', async () => {
		mountForm();
		await expect.element(create).toBeDisabled();
		await expect.element(create).toHaveTextContent('Create translation');
		await chooseLanguage('deutsch');
		await expect.element(create).toBeEnabled();
		await expect.element(create).toHaveTextContent('Create German translation');
		await field.fill('deut');
		await expect.element(create).toBeDisabled();
	});

	it('opens a new translation of exactly the loaded revision', async () => {
		mountForm();
		await chooseLanguage('deutsch');
		await create.click();
		const opened = readOpenedPath();
		expect(opened.pathname).toBe(NEW_ARTICLE_PATH);
		expect(opened.searchParams.get('translate')).toBe(ORIGINAL_ID);
		expect(opened.searchParams.get('revision')).toBe(REVISION_ID);
		expect(opened.searchParams.get('language')).toBe('de');
		expect(opened.searchParams.get('id')).toMatch(/^[0-9a-f-]{36}$/);
		expect(fetchMock).toHaveBeenCalledWith(ARTICLE_PATH, expect.anything());
	});

	it('cancels without opening anything', async () => {
		mountForm();
		await page.getByRole('button', { name: 'Cancel' }).click();
		expect(oncancel).toHaveBeenCalledOnce();
		expect(onopen).not.toHaveBeenCalled();
	});
});

describe('existing versions', () => {
	it('names up to three existing languages', async () => {
		addVersions('fr', 'es', 'it');
		mountForm();
		await expect
			.element(field)
			.toHaveAccessibleDescription('Already available in French, Italian, and Spanish.');
	});

	it('counts many existing languages and ignores the original itself', async () => {
		const languages = CONTENT_LANGUAGES.filter((code) => code !== 'en' && code !== 'und');
		addVersions(...languages.slice(0, 54));
		mountForm();
		await expect.element(field).toHaveAccessibleDescription('Already available in 54 languages.');
	});

	it('offers no existing language for choosing', async () => {
		addVersions('fr');
		mountForm();
		await field.fill('french');
		await expect
			.element(page.getByRole('option', { name: /^French\s*Already available$/ }))
			.toHaveAttribute('aria-disabled', 'true');
		await field.fill('english');
		await expect
			.element(page.getByRole('option', { name: /^English\s*Original$/ }))
			.toHaveAttribute('aria-disabled', 'true');
	});

	it('points out that a regional variant becomes a separate version', async () => {
		mountForm();
		await chooseLanguage('en-GB');
		await expect.element(create).toHaveTextContent('Create British English translation');
		await expect
			.element(field)
			.toHaveAccessibleDescription(
				'This article already exists in English. British English becomes a separate version.'
			);
	});

	it('does not mention a related version for an unrelated language', async () => {
		mountForm();
		await chooseLanguage('deutsch');
		await expect.element(field).not.toHaveAccessibleDescription(/already exists/);
	});
});

describe('unpublished changes', () => {
	it('warns when the account has an unpublished draft of the original', async () => {
		server.drafts.set('draft-original', {
			owner: ADA.id,
			redactionGeneration: 0,
			document: createNewDocument(() => crypto.randomUUID(), 'article'),
			draft: {
				id: 'draft-original',
				kind: 'article',
				version: 1,
				articleId: ORIGINAL_ID,
				baseRevisionId: REVISION_ID,
				slug: null,
				language: 'en',
				translationSource: null,
				title: 'Granite',
				updatedAt: '2026-12-18T11:00:00Z'
			}
		});
		mountForm();
		await expect
			.element(page.getByText('Your unpublished changes to “Granite” are not included.'))
			.toBeVisible();
	});

	it('warns about changes of the open editor that are not saved yet', async () => {
		mountForm({ hasUnsavedChanges: true });
		await expect
			.element(page.getByText('Your unpublished changes to “Granite” are not included.'))
			.toBeVisible();
	});

	it('stays silent without unpublished changes', async () => {
		mountForm();
		await expect.element(create).toBeVisible();
		await expect.element(page.getByText(/unpublished changes/)).not.toBeInTheDocument();
	});
});

describe('existing translation drafts', () => {
	it('offers to continue the only draft in that language', async () => {
		storeDraft('draft-de');
		storeDraft('draft-fr', { language: 'fr' });
		storeDraft('draft-other', { translated: false });
		mountForm();
		await chooseLanguage('deutsch');
		await create.click();
		await expect
			.element(page.getByText(/^You already have a draft of this article in German, last changed/))
			.toBeVisible();
		expect(onopen).not.toHaveBeenCalled();
		await page.getByRole('button', { name: 'Continue draft' }).click();
		expect(readOpenedPath().pathname).toBe('/studio/drafts/draft-de');
	});

	it('starts a new translation despite an existing draft', async () => {
		storeDraft('draft-de');
		mountForm();
		await chooseLanguage('deutsch');
		await create.click();
		await page.getByRole('button', { name: 'Start a new one' }).click();
		const opened = readOpenedPath();
		expect(opened.pathname).toBe(NEW_ARTICLE_PATH);
		expect(opened.searchParams.get('revision')).toBe(REVISION_ID);
		expect(opened.searchParams.get('language')).toBe('de');
	});

	it('returns to the form with Back', async () => {
		storeDraft('draft-de');
		mountForm();
		await chooseLanguage('deutsch');
		await create.click();
		await page.getByRole('button', { name: 'Back' }).click();
		await expect.element(field).toHaveValue('German');
		await expect.element(create).toBeEnabled();
	});

	it('lists several drafts in that language', async () => {
		storeDraft('draft-older', { title: 'Older draft', updatedAt: '2026-12-17T09:00:00Z' });
		storeDraft('draft-newer', { title: 'Newer draft', updatedAt: '2026-12-18T09:00:00Z' });
		mountForm();
		await chooseLanguage('deutsch');
		await create.click();
		await expect
			.element(page.getByText('You already have 2 drafts of this article in German.'))
			.toBeVisible();
		const drafts = page.getByRole('list', { name: 'Your German drafts' });
		await expect.element(drafts.getByRole('button')).toHaveLength(2);
		await drafts.getByRole('button', { name: /^Older draft/ }).click();
		expect(readOpenedPath().pathname).toBe('/studio/drafts/draft-older');
	});

	it('continues the latest of several drafts', async () => {
		storeDraft('draft-older', { title: 'Older draft', updatedAt: '2026-12-17T09:00:00Z' });
		storeDraft('draft-newer', { title: 'Newer draft', updatedAt: '2026-12-18T09:00:00Z' });
		mountForm();
		await chooseLanguage('deutsch');
		await create.click();
		await page.getByRole('button', { name: 'Continue latest draft' }).click();
		expect(readOpenedPath().pathname).toBe('/studio/drafts/draft-newer');
	});
});

describe('article without a language', () => {
	it('asks to set the language first', async () => {
		articleLanguage = 'und';
		mountForm();
		await expect
			.element(page.getByText(/^The language of “Granite” is not specified\./))
			.toBeVisible();
		await expect.element(field).not.toBeInTheDocument();
		await page.getByRole('button', { name: 'Set language…' }).click();
		expect(onsetlanguage).toHaveBeenCalledOnce();
		expect(onopen).not.toHaveBeenCalled();
	});
});

describe('signed out and failures', () => {
	it('asks to sign in and reloads afterwards', async () => {
		server.account = null;
		mountForm();
		await expect
			.element(
				page.getByText('Sign in to create a translation. Your draft is saved to your account.')
			)
			.toBeVisible();
		await expect
			.element(page.getByRole('link', { name: 'Sign in in a new tab' }))
			.toHaveAttribute('target', '_blank');
		server.account = ADA;
		await page.getByRole('button', { name: 'Continue' }).click();
		await expect.element(field).toBeVisible();
	});

	it('offers to try again after a failed load', async () => {
		articleStatus = 500;
		mountForm();
		await expect
			.element(page.getByRole('alert'))
			.toHaveTextContent('The article could not be loaded. Nothing was created.');
		await expect.element(field).not.toBeInTheDocument();
		articleStatus = 200;
		await page.getByRole('button', { name: 'Try again' }).click();
		await expect.element(field).toBeVisible();
		await expect.element(page.getByRole('alert')).not.toBeInTheDocument();
	});

	it('fails when the server cannot be reached for the drafts', async () => {
		server.online = false;
		mountForm();
		await expect.element(page.getByRole('button', { name: 'Try again' })).toBeVisible();
		expect(onopen).not.toHaveBeenCalled();
	});
});

describe('preselected language', () => {
	it('preselects an available language', async () => {
		mountForm({ initialLanguage: 'de' });
		await expect.element(field).toHaveValue('German');
		await expect.element(create).toBeEnabled();
		await create.click();
		expect(readOpenedPath().searchParams.get('language')).toBe('de');
	});

	it('ignores a language that is already available', async () => {
		addVersions('de');
		mountForm({ initialLanguage: 'de' });
		await expect.element(field).toHaveValue('');
		await expect.element(create).toBeDisabled();
	});

	it('ignores the language of the original', async () => {
		mountForm({ initialLanguage: 'en' });
		await expect.element(field).toHaveValue('');
		await expect.element(create).toBeDisabled();
	});

	it('ignores an invalid language', async () => {
		mountForm({ initialLanguage: 'xx-invalid' });
		await expect.element(field).toHaveValue('');
		await expect.element(create).toBeDisabled();
	});
});
