// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import { closePage, openPage, query } from '#lib/testing/page-harness.ts';
import LanguageVersions from './LanguageVersions.svelte';
import type { ArticleTranslations } from './translations.ts';

const GROUP_ID = '0193f1a0-0000-7000-8000-000000000001';
const SELF_ID = '0193f1a0-0000-7000-8000-000000000010';
const FRENCH_ID = '0193f1a0-0000-7000-8000-000000000011';
const GERMAN_ID = '0193f1a0-0000-7000-8000-000000000012';
const SECOND_FRENCH_ID = '0193f1a0-0000-7000-8000-000000000013';
const NO_LANGUAGE_ID = '0193f1a0-0000-7000-8000-000000000014';

const article = { language: 'en', slug: 'granite', title: 'Granite' };
const english = { articleId: SELF_ID, language: 'en', slug: 'granite', title: 'Granite' };
const french = { articleId: FRENCH_ID, language: 'fr', slug: 'granit', title: 'Granit' };
const german = { articleId: GERMAN_ID, language: 'de', slug: 'granit', title: 'Granit (Gestein)' };

const SEARCH_RESULTS = [
	[SELF_ID, 'en', 'Granite'],
	[FRENCH_ID, 'fr', 'Granit'],
	[SECOND_FRENCH_ID, 'fr', 'Granit (autre)'],
	[NO_LANGUAGE_ID, '', 'Granite without language'],
	[GERMAN_ID, 'de', 'Granit (Gestein)']
].map(([id, language, title]) => ({
	id,
	slug: 'granit',
	language,
	title,
	updated_at: '2026-12-01T00:00:00Z',
	excerpt: []
}));

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

interface Call {
	method: string;
	path: string;
	headers: Record<string, string>;
	body: unknown;
}

let calls: Call[];
let current: { group_id: string | null; translations: unknown[] };

function toWire(version: typeof english) {
	return {
		article_id: version.articleId,
		language: version.language,
		slug: version.slug,
		title: version.title
	};
}

function pickToken(headers: HeadersInit | undefined): Record<string, string> {
	const token = new Headers(headers).get('X-CSRF-Token');
	return token === null ? {} : { 'X-CSRF-Token': token };
}

function json(body: unknown, status = 200) {
	return Response.json(body, { status });
}

function installApi(): void {
	vi.stubGlobal('fetch', (input: RequestInfo | URL, init?: RequestInit) => {
		const path = input instanceof Request ? input.url : String(input);
		const method = init?.method ?? 'GET';
		calls.push({
			method,
			path,
			headers: pickToken(init?.headers),
			body: typeof init?.body === 'string' ? JSON.parse(init.body) : undefined
		});
		if (path === '/api/v1/account') {
			return Promise.resolve(
				json({
					account: { id: SELF_ID, username: 'ada', display_name: 'Ada', default_avatar_color: 1 }
				})
			);
		}
		if (path === '/api/v1/auth/session') return Promise.resolve(json({ csrf_token: 'token-1' }));
		if (path.startsWith('/api/v1/search')) {
			return Promise.resolve(json({ articles: SEARCH_RESULTS, next_cursor: null }));
		}
		if (method === 'PUT') {
			current = { group_id: GROUP_ID, translations: [english, french, german].map(toWire) };
			return Promise.resolve(json(current));
		}
		if (method === 'DELETE') {
			current = { group_id: GROUP_ID, translations: [english, german].map(toWire) };
			return Promise.resolve(new Response(null, { status: 204 }));
		}
		return Promise.resolve(json(current));
	});
}

function open(width: number, translations: ArticleTranslations) {
	return openPage(width, LanguageVersions, { article, translations });
}

const linked: ArticleTranslations = { groupId: GROUP_ID, versions: [english, french] };

function removeButton() {
	return page.getByRole('button', { name: 'Remove link: Granit' });
}

function writes(): Call[] {
	return calls.filter(({ method }) => method === 'PUT' || method === 'DELETE');
}

beforeEach(() => {
	calls = [];
	current = { group_id: GROUP_ID, translations: [english, french].map(toWire) };
	installApi();
});

afterEach(async () => {
	await closePage();
	document.documentElement.style.fontSize = '';
});

describe('LanguageVersions', () => {
	it('lists the versions with their language names and no action for this article', async () => {
		await open(800, linked);

		await expect.element(page.getByText('This article')).toBeVisible();
		await expect.element(page.getByText('French')).toBeVisible();
		expect(document.querySelectorAll('ol a')).toHaveLength(2);
		expect(document.querySelectorAll('[data-control="remove"]')).toHaveLength(1);
	});

	it('removes a link after a confirmation and announces it', async () => {
		await open(800, linked);

		await removeButton().click();

		await expect.element(page.getByText('Remove this link?', { exact: false })).toBeVisible();
		await expect.element(page.getByText('French')).toBeVisible();
		await vi.waitFor(() => expect(document.activeElement).toBe(query('[data-control="confirm"]')));
		expect(writes()).toEqual([]);

		await page.getByRole('button', { name: 'Remove', exact: true }).click();

		await expect.element(page.getByText('Granit is no longer linked.')).toBeVisible();
		expect(writes()).toEqual([
			expect.objectContaining({
				method: 'DELETE',
				path: `/api/v1/articles/${FRENCH_ID}/translation-group?group_id=${GROUP_ID}`,
				headers: { 'X-CSRF-Token': 'token-1' }
			})
		]);
		expect(document.querySelectorAll('ol a')).toHaveLength(2);
		expect(document.body.textContent).toContain('Granit (Gestein)');
	});

	it('returns focus to the removal button after Cancel and Escape', async () => {
		await open(800, linked);

		await removeButton().click();
		await page.getByRole('button', { name: 'Cancel' }).click();
		await vi.waitFor(() => expect(document.activeElement).toBe(query('[data-control="remove"]')));
		expect(document.querySelector('[data-control="confirm"]')).toBeNull();

		await removeButton().click();
		await vi.waitFor(() => expect(document.activeElement).toBe(query('[data-control="confirm"]')));
		await userEvent.keyboard('{Escape}');
		await vi.waitFor(() => expect(document.activeElement).toBe(query('[data-control="remove"]')));
		expect(document.querySelector('[data-control="confirm"]')).toBeNull();
		expect(writes()).toEqual([]);
	});

	it('links an article found by the search and leaves out unsuitable results', async () => {
		await open(800, { groupId: GROUP_ID, versions: [english, french] });

		await page.getByLabelText('Title or address').fill('granit');
		await page.getByRole('button', { name: 'Search' }).click();

		await expect.element(page.getByRole('button', { name: 'Link Granit (Gestein)' })).toBeVisible();
		const results = query('[aria-label="Search results"]');
		expect(results.querySelectorAll('li')).toHaveLength(1);

		await page.getByRole('button', { name: 'Link Granit (Gestein)' }).click();

		await expect.element(page.getByText('Granit (Gestein) is now linked.')).toBeVisible();
		expect(writes()).toEqual([
			expect.objectContaining({
				method: 'PUT',
				path: `/api/v1/articles/${SELF_ID}/translation-group`,
				body: { article_id: GERMAN_ID },
				headers: { 'X-CSRF-Token': 'token-1' }
			})
		]);
		expect(document.querySelector('[aria-label="Search results"]')).toBeNull();
		expect(document.querySelectorAll('ol a')).toHaveLength(3);
	});

	it('says so when no result can be linked', async () => {
		await open(800, { groupId: GROUP_ID, versions: [english, french, german] });

		await page.getByLabelText('Title or address').fill('granit');
		await page.getByRole('button', { name: 'Search' }).click();

		await expect
			.element(page.getByText('No article in a language that is still free matches your search.'))
			.toBeVisible();
	});

	it('shows the conflict and the current list when the group changed', async () => {
		await open(800, linked);
		const send = globalThis.fetch;
		vi.stubGlobal('fetch', (input: RequestInfo | URL, init?: RequestInit) =>
			init?.method === 'DELETE'
				? Promise.resolve(json({ error: { code: 'translation_group_conflict', message: '' } }, 409))
				: send(input, init)
		);

		await removeButton().click();
		await page.getByRole('button', { name: 'Remove', exact: true }).click();

		await expect
			.element(page.getByText('The language versions changed in the meantime', { exact: false }))
			.toBeVisible();
		await vi.waitFor(() => expect(document.activeElement).toBe(query('[data-control="remove"]')));
	});

	it('only offers the explanation without a language', async () => {
		await openPage(800, LanguageVersions, {
			article: { language: '', slug: 'granite', title: 'Granite' },
			translations: {
				groupId: null,
				versions: [{ ...english, language: '' }]
			}
		});

		await expect
			.element(page.getByText('This article has no language yet', { exact: false }))
			.toBeVisible();
		expect(query('main').querySelector('form')).toBeNull();
		expect(document.querySelector('[data-control="remove"]')).toBeNull();
	});

	it.each([
		['fits at 320 px', 320, ''],
		['fits at 320 px with a doubled font size', 320, '200%']
	])('%s while confirming and showing results', async (_, width, fontSize) => {
		document.documentElement.style.fontSize = fontSize;
		await open(width, linked);

		await removeButton().click();
		await page.getByLabelText('Title or address').fill('granit');
		await page.getByRole('button', { name: 'Search' }).click();
		await expect.element(page.getByRole('button', { name: 'Link Granit (Gestein)' })).toBeVisible();

		expect(document.documentElement.scrollWidth).toBe(width);
		for (const control of query('main').querySelectorAll('button, input, a')) {
			const { left, right } = control.getBoundingClientRect();
			expect(left).toBeGreaterThanOrEqual(0);
			expect(right).toBeLessThanOrEqual(width);
		}
	});
});
