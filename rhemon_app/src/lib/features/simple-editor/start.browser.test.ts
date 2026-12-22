// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, expect, it, vi } from 'vitest';
import { page } from 'vitest/browser';
import StudioLoader from '#lib/features/studio/StudioLoader.svelte';
import { closePage, openPage, query, signOutTestAccount } from '#lib/testing/page-harness.ts';
import { page as pageState } from '#lib/testing/page-state.ts';
import { SIMPLE_HOST } from './simple-host.ts';
import SimpleStart from './SimpleStart.svelte';
import { PHONE_WIDTH } from './testing.ts';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));
vi.mock('$app/navigation', () => ({
	goto: vi.fn(() => Promise.resolve()),
	afterNavigate: () => {},
	beforeNavigate: () => {},
	onNavigate: () => {}
}));

afterEach(closePage);

it('asks signed-out visitors to sign in before they edit', async () => {
	pageState.route.id = '/edit/drafts/new';
	signOutTestAccount();
	await openPage(PHONE_WIDTH, StudioLoader, {
		host: SIMPLE_HOST,
		target: { kind: 'new' as const, id: 'new-1' }
	});

	await expect.element(page.getByRole('heading', { level: 1, name: /Sign in/ })).toBeVisible();
	const link = page.elementLocator(query('main')).getByRole('link', { name: 'Sign in' });
	await expect.element(link).toHaveAttribute('href', expect.stringMatching(/^\/login\?return=/));
	expect(document.documentElement.scrollWidth).toBeLessThanOrEqual(PHONE_WIDTH);
});

it('lists drafts only after signing in and links to Studio', async () => {
	pageState.route.id = '/edit';
	signOutTestAccount();
	await openPage(PHONE_WIDTH, SimpleStart, {});

	const main = page.elementLocator(query('main'));
	await expect
		.element(main.getByRole('link', { name: 'Sign in' }))
		.toHaveAttribute('href', '/login?return=%2Fedit');
	await expect.element(main.getByRole('button', { name: 'New article' })).toBeVisible();
	await expect
		.element(main.getByRole('link', { name: /Studio/ }))
		.toHaveAttribute('href', '/studio');
	expect(document.documentElement.scrollWidth).toBeLessThanOrEqual(PHONE_WIDTH);
});
