// SPDX-License-Identifier: AGPL-3.0-only

import { flushSync } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import ArticleTabs from '#lib/features/articles/ArticleTabs.svelte';
import {
	answerError,
	CSRF_TOKEN,
	installFakeApi,
	listWrites,
	type ApiAnswer
} from '#lib/features/console/testing/fake-api.ts';
import {
	closePage,
	openPage,
	query,
	signInTestAccount,
	signOutTestAccount
} from '#lib/testing/page-harness.ts';

const PATH = '/api/v1/account/watchlist/en%3Agranite';
const NO_CONTENT: ApiAnswer = () => new Response(null, { status: 204 });
const NOT_WATCHING: ApiAnswer = () => Response.json({ watching: false });

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

type ArticleView = 'article' | 'history' | 'discussion' | null;

async function openTabs(
	answers: Record<string, ApiAnswer>,
	{ width = 1280, active = 'article' }: { width?: number; active?: ArticleView } = {}
) {
	const calls = installFakeApi(answers);
	await openPage(width, ArticleTabs, { address: { language: 'en', slug: 'granite' }, active });
	return calls;
}

function findToggle(name: string) {
	return page.getByRole('button', { name, exact: true });
}

beforeEach(signInTestAccount);
afterEach(closePage);

describe('watching an article', () => {
	it.each(['article', 'history', 'discussion'] as const)(
		'is offered on the %s page and saved with the session token',
		async (active) => {
			const calls = await openTabs(
				{ [`GET ${PATH}`]: NOT_WATCHING, [`PUT ${PATH}`]: NO_CONTENT },
				{ active }
			);
			await expect.element(findToggle('Watch')).toHaveAttribute('aria-pressed', 'false');

			await userEvent.click(findToggle('Watch'));

			await expect.element(findToggle('Watching')).toHaveAttribute('aria-pressed', 'true');
			expect(listWrites(calls)).toEqual([
				{ method: 'PUT', path: PATH, csrfToken: CSRF_TOKEN, body: undefined }
			]);
			expect(document.activeElement).toBe(findToggle('Watching').element());
		}
	);

	it('ends with another click and ignores clicks while it is pending', async () => {
		const calls = await openTabs({
			[`GET ${PATH}`]: () => Response.json({ watching: true }),
			[`DELETE ${PATH}`]: NO_CONTENT
		});
		await expect.element(findToggle('Watching')).toBeVisible();
		const toggle = findToggle('Watching').element() as HTMLButtonElement;

		toggle.click();
		toggle.click();
		flushSync();
		expect(toggle.getAttribute('aria-disabled')).toBe('true');

		await expect.element(findToggle('Watch')).toHaveAttribute('aria-pressed', 'false');
		expect(listWrites(calls).map(({ method }) => method)).toEqual(['DELETE']);
	});

	it('explains a full watchlist and links to it', async () => {
		await openTabs(
			{
				[`GET ${PATH}`]: NOT_WATCHING,
				[`PUT ${PATH}`]: () => answerError(409, 'watchlist_full')
			},
			{ width: 320 }
		);
		await userEvent.click(findToggle('Watch'));

		await expect
			.element(page.getByRole('alert').getByText(/Your watchlist is full\./))
			.toBeVisible();
		expect(query('[role="alert"] a').getAttribute('href')).toBe('/watchlist');
		await expect.element(findToggle('Watch')).toHaveAttribute('aria-pressed', 'false');
		expect(document.documentElement.scrollWidth).toBe(320);
	});

	it('keeps the state after a failure and can be tried again', async () => {
		let failing = true;
		await openTabs({
			[`GET ${PATH}`]: NOT_WATCHING,
			[`PUT ${PATH}`]: (call) => (failing ? answerError(503, 'service_busy') : NO_CONTENT(call))
		});
		await userEvent.click(findToggle('Watch'));
		await expect.element(page.getByText('Your watchlist was not changed')).toBeVisible();
		expect(document.querySelector('[role="alert"] a')).toBeNull();

		failing = false;
		await userEvent.click(findToggle('Watch'));
		await expect.element(findToggle('Watching')).toBeVisible();
		expect(document.querySelector('[role="alert"]')).toBeNull();
	});

	it('is hidden without the endpoint', async () => {
		const calls = await openTabs({});
		await vi.waitFor(() => expect(calls.map(({ path }) => path)).toContain(PATH));
		await new Promise((resolve) => setTimeout(resolve, 100));

		expect(document.querySelector('.article-tabs button')).toBeNull();
		expect(document.querySelector('.article-tabs .tools')).toBeNull();
		expect(document.querySelector('[role="alert"]')).toBeNull();
	});

	it('is not offered on pages of single versions', async () => {
		const calls = await openTabs({ [`GET ${PATH}`]: NOT_WATCHING }, { active: null });
		await new Promise((resolve) => setTimeout(resolve, 100));

		expect(document.querySelector('.article-tabs button')).toBeNull();
		expect(calls.map(({ path }) => path)).not.toContain(PATH);
	});

	it('shows nothing and requests nothing when signed out', async () => {
		const calls = await openSignedOut();

		expect(document.querySelector('.article-tabs button')).toBeNull();
		expect(calls.filter(({ path }) => /watchlist|notifications/.test(path))).toEqual([]);
	});
});

async function openSignedOut() {
	signOutTestAccount();
	const calls = await openTabs({
		'GET /api/v1/account': () => answerError(401, 'unauthenticated')
	});
	await new Promise((resolve) => setTimeout(resolve, 100));
	return calls;
}
