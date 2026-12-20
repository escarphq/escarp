// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, expect, it, vi } from 'vitest';
import { closePage, openPage, query, signInTestAccount } from '#lib/testing/page-harness.ts';
import { openOwnProfile } from '#lib/testing/profile-page.ts';
import ArticleTabs from './ArticleTabs.svelte';

const WIDTH = 1280;

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

afterEach(closePage);

function listStudioLinks(): string[] {
	return Array.from(document.querySelectorAll('a'))
		.map((link) => link.getAttribute('href') ?? '')
		.filter((href) => href.includes('/studio'));
}

it('leaves articles and the account menu without Studio links while Studio is disabled', async () => {
	signInTestAccount();
	await openPage(WIDTH, ArticleTabs, {
		address: { language: 'en', slug: 'granite' },
		active: 'article' as const
	});
	query('.account-menu .trigger').click();
	await vi.waitFor(() => expect(query('.account-menu [role="menu"]').checkVisibility()).toBe(true));

	expect(listStudioLinks()).toEqual([]);
});

it('leaves the own profile without a Studio link while Studio is disabled', async () => {
	signInTestAccount();
	await openOwnProfile(WIDTH);

	expect(listStudioLinks()).toEqual([]);
});
