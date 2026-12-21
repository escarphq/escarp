// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import { page as currentPage } from '$app/state';
import {
	answerError,
	installFakeApi,
	listWrites,
	type ApiAnswer
} from '#lib/features/console/testing/fake-api.ts';
import { ARTICLE_JSON } from '#lib/testing/changes.ts';
import {
	closePage,
	openPage,
	query,
	signInTestAccount,
	signOutTestAccount
} from '#lib/testing/page-harness.ts';
import WatchlistPage from '../../../routes/watchlist/+page.svelte';

const LIST_PATH = '/api/v1/account/watchlist';
const LONG_WORD = 'Pneumonoultramicroscopicsilicovolcanoconiosis'.repeat(2);
const ARTICLE_PAGE_URL = currentPage.url;
const NO_CONTENT: ApiAnswer = () => new Response(null, { status: 204 });

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

function createEntry(id: string, overrides: Record<string, unknown> = {}) {
	return {
		article: { ...ARTICLE_JSON, id, slug: id, title: id, ...overrides },
		watched_at: '2026-12-20T10:00:00Z',
		last_changed_at: '2026-12-21T08:30:00Z'
	};
}

function serve(articles: unknown[], nextCursor: string | null = null): ApiAnswer {
	return () => Response.json({ articles, next_cursor: nextCursor });
}

async function openWatchlist(answers: Record<string, ApiAnswer>, width = 1280) {
	const calls = installFakeApi(answers);
	await openPage(width, WatchlistPage, {});
	return calls;
}

function findButton(name: string) {
	return page.getByRole('button', { name, exact: true });
}

beforeEach(() => {
	signInTestAccount();
	currentPage.url = new URL('https://rhemon.example/watchlist');
});

afterEach(async () => {
	await closePage();
	currentPage.url = ARTICLE_PAGE_URL;
});

describe('the watchlist', () => {
	it('lists articles in their language with links to history and discussion', async () => {
		await openWatchlist({
			[`GET ${LIST_PATH}`]: serve([createEntry('granit', { language: 'de', title: 'Granit' })])
		});
		await expect.element(page.getByRole('link', { name: 'Granit' })).toHaveAttribute('lang', 'de');

		const list = page.getByRole('list', { name: 'Watchlist' });
		const links = list
			.getByRole('link')
			.elements()
			.map((link) => link.getAttribute('href'));
		expect(links).toEqual([
			'/articles/de/granit',
			'/articles/de/granit/history',
			'/articles/de/granit/discussion'
		]);
		const text = list.element().textContent;
		expect(text).toContain('German');
		expect(text).toContain('Last changed December 21, 2026, 08:30 UTC');
		expect(query('meta[name="robots"]').getAttribute('content')).toBe('noindex');
	});

	it('removes an article and puts it back with the focus on the next action', async () => {
		const calls = await openWatchlist({
			[`GET ${LIST_PATH}`]: serve([createEntry('granite'), createEntry('basalt')]),
			[`DELETE ${LIST_PATH}/granite`]: NO_CONTENT,
			[`PUT ${LIST_PATH}/granite`]: NO_CONTENT
		});
		await userEvent.click(findButton('Remove').first());

		await expect.element(page.getByText('granite is no longer on your watchlist.')).toBeVisible();
		await vi.waitFor(() => expect(document.activeElement).toBe(findButton('Undo').element()));
		expect(page.getByRole('link', { name: 'granite', exact: true }).elements()).toEqual([]);

		await userEvent.keyboard('{Enter}');

		await expect.element(page.getByRole('link', { name: 'granite', exact: true })).toBeVisible();
		await vi.waitFor(() =>
			expect(document.activeElement).toBe(findButton('Remove').first().element())
		);
		expect(listWrites(calls).map(({ method, path }) => `${method} ${path}`)).toEqual([
			`DELETE ${LIST_PATH}/granite`,
			`PUT ${LIST_PATH}/granite`
		]);
	});

	it('keeps an article that could not be removed', async () => {
		await openWatchlist({
			[`GET ${LIST_PATH}`]: serve([createEntry('granite')]),
			[`DELETE ${LIST_PATH}/granite`]: () => answerError(503, 'service_busy')
		});
		await userEvent.click(findButton('Remove'));

		await expect
			.element(page.getByRole('alert').getByText(/Your watchlist was not changed/))
			.toBeVisible();
		await expect.element(page.getByRole('link', { name: 'granite', exact: true })).toBeVisible();
	});

	it('loads more articles with the cursor and moves the focus to them', async () => {
		const calls = await openWatchlist({
			[`GET ${LIST_PATH}`]: ({ path }) =>
				path.includes('cursor=older')
					? Response.json({ articles: [createEntry('basalt')], next_cursor: null })
					: Response.json({ articles: [createEntry('granite')], next_cursor: 'older' })
		});
		await userEvent.click(findButton('Show more'));

		await expect.element(page.getByRole('link', { name: 'basalt', exact: true })).toBeVisible();
		await vi.waitFor(() => expect(document.activeElement?.textContent).toContain('basalt'));
		expect(findButton('Show more').elements()).toEqual([]);
		expect(calls.map(({ path }) => path)).toContain(`${LIST_PATH}?limit=50&cursor=older`);
	});

	it('explains how to watch an article while it is empty', async () => {
		await openWatchlist({ [`GET ${LIST_PATH}`]: serve([]) });

		await expect.element(page.getByText('You are not watching any articles yet.')).toBeVisible();
		await expect.element(page.getByText(/select “Watch” above the text/)).toBeVisible();
		await expect
			.element(page.getByRole('link', { name: 'Search for an article' }))
			.toHaveAttribute('href', '/search');
	});

	it('offers a retry when it cannot be loaded', async () => {
		let failing = true;
		await openWatchlist({
			[`GET ${LIST_PATH}`]: (call) =>
				failing ? answerError(503, 'service_busy') : serve([createEntry('granite')])(call)
		});
		await expect.element(page.getByText('Your watchlist could not be loaded')).toBeVisible();

		failing = false;
		await userEvent.click(findButton('Try again'));
		await expect.element(page.getByRole('link', { name: 'granite', exact: true })).toBeVisible();
	});

	it('asks signed-out readers to sign in and returns them without a private request', async () => {
		signOutTestAccount();
		const calls = await openWatchlist({
			'GET /api/v1/account': () => answerError(401, 'unauthenticated')
		});

		await expect.element(page.getByText('Sign in to see your watchlist')).toBeVisible();
		expect(query('main a').getAttribute('href')).toBe('/login?return=%2Fwatchlist');
		expect(calls.map(({ path }) => path)).toEqual(['/api/v1/account']);
	});

	it('fits into 320 px', async () => {
		await openWatchlist(
			{
				[`GET ${LIST_PATH}`]: serve([createEntry('granite', { title: LONG_WORD })], 'older'),
				[`DELETE ${LIST_PATH}/granite`]: NO_CONTENT
			},
			320
		);
		await expect.element(findButton('Remove')).toBeVisible();
		expect(document.documentElement.scrollWidth).toBe(320);

		await userEvent.click(findButton('Remove'));
		await expect.element(findButton('Undo')).toBeVisible();
		expect(document.documentElement.scrollWidth).toBe(320);
	});
});
