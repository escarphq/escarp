// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import { goto } from '$app/navigation';
import { resolve } from '$app/paths';
import { page as currentPage } from '$app/state';
import { readReturnPath } from '#lib/features/auth/return-path.ts';
import {
	closePage,
	openPage,
	query,
	signInTestAccount,
	signOutTestAccount
} from '#lib/testing/page-harness.ts';
import { openOwnProfile } from '#lib/testing/profile-page.ts';
import LoginPage from '../../../routes/login/+page.svelte';
import ArticleTabs from './ArticleTabs.svelte';

const WIDTH = 1280;
const ADDRESS = { language: 'en', slug: 'granite' };
const ARTICLE_PAGE_URL = currentPage.url;

vi.mock('$app/env/public', () => ({
	RHEMON_TERMS_URL: undefined,
	RHEMON_PRIVACY_URL: undefined,
	RHEMON_LEGAL_NOTICE_URL: undefined,
	RHEMON_SOURCE_CODE_URL: undefined,
	RHEMON_STUDIO_ENABLED: true
}));
vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));
vi.mock('$app/navigation', () => ({
	goto: vi.fn(() => Promise.resolve()),
	afterNavigate: () => {},
	beforeNavigate: () => {},
	onNavigate: () => {}
}));

afterEach(async () => {
	await closePage();
	currentPage.url = ARTICLE_PAGE_URL;
	vi.mocked(goto).mockClear();
});

function findLink(name: string, scope = 'a'): HTMLAnchorElement | undefined {
	return Array.from(document.querySelectorAll<HTMLAnchorElement>(scope)).find(
		(link) => link.textContent.trim() === name
	);
}

async function openArticleTabs(): Promise<void> {
	await openPage(WIDTH, ArticleTabs, { address: ADDRESS, active: 'article' as const });
}

async function openAccountMenu(): Promise<void> {
	query('.account-menu .trigger').click();
	await vi.waitFor(() => expect(query('.account-menu [role="menu"]').checkVisibility()).toBe(true));
}

const EDIT_PATH = resolve('/edit/[article]', { article: 'en:granite' });

describe('editor entries', () => {
	it('open the article in the editor for signed-in readers', async () => {
		signInTestAccount();
		await openArticleTabs();

		expect(findLink('Edit')?.getAttribute('href')).toBe(EDIT_PATH);
	});

	it('send signed-out readers to the sign-in page first', async () => {
		signOutTestAccount();
		await openArticleTabs();

		const href = findLink('Edit')?.getAttribute('href') ?? '';
		const signInUrl = new URL(href, currentPage.url.origin);
		expect(signInUrl.pathname).toBe(resolve('/login'));
		expect(readReturnPath(signInUrl)).toBe(EDIT_PATH);
	});

	it('offer to create an article in the account menu', async () => {
		signInTestAccount();
		await openArticleTabs();
		await openAccountMenu();

		const link = findLink('Create article', '[role="menu"] a');
		expect(link?.getAttribute('href')).toBe(resolve('/edit/drafts/new'));
		expect(link?.getAttribute('role')).toBe('menuitem');
	});

	it('return to the editor after signing in', async () => {
		signOutTestAccount();
		currentPage.url = new URL(
			`/login?${new URLSearchParams({ return: EDIT_PATH })}`,
			ARTICLE_PAGE_URL.origin
		);
		await openPage(WIDTH, LoginPage, {});
		(query('input[name="identifier"]') as HTMLInputElement).value = 'ada';
		query('input[name="identifier"]').dispatchEvent(new Event('input', { bubbles: true }));
		(query('input[name="password"]') as HTMLInputElement).value = 'correct horse';
		query('input[name="password"]').dispatchEvent(new Event('input', { bubbles: true }));
		signInTestAccount();

		query('form button[type="submit"]').click();

		await vi.waitFor(() => expect(goto).toHaveBeenCalledWith(EDIT_PATH));
	});

	it('offer to design the own profile page', async () => {
		signInTestAccount();
		await openOwnProfile(WIDTH);

		expect(findLink('Design profile page')?.getAttribute('href')).toBe(
			resolve('/studio/drafts/profile')
		);
	});
});
