// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import { page } from 'vitest/browser';
import ArticleTabs from '#lib/features/articles/ArticleTabs.svelte';
import {
	answerError,
	answerPermissions,
	installFakeApi,
	type ApiAnswer
} from '#lib/features/console/testing/fake-api.ts';
import { closePage, openPage, query } from '#lib/testing/page-harness.ts';

const PATH = '/api/v1/articles/en%3Agranite/protection';
const PROTECTION = {
	id: 'p1',
	reason: 'Edit war',
	created_at: '2026-12-20T10:00:00Z',
	expires_at: '2099-12-24T17:00:00Z'
};

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

async function openTabs(width: number, answers: Record<string, ApiAnswer>) {
	const calls = installFakeApi(answers);
	await openPage(width, ArticleTabs, {
		address: { language: 'en', slug: 'granite' },
		active: 'article' as const
	});
	await vi.waitFor(() => expect(calls.map(({ path }) => path)).toContain(PATH));
	return calls;
}

function protect(canEdit: boolean): ApiAnswer {
	return () => Response.json({ protection: PROTECTION, can_edit: canEdit });
}

afterEach(closePage);

describe('the protection notice of an article', () => {
	it('explains reason and end to readers', async () => {
		await openTabs(320, { [`GET ${PATH}`]: protect(false) });

		await expect
			.element(page.getByText(/This article is protected until December 24, 2099/))
			.toBeVisible();
		await expect.element(page.getByText('Reason: Edit war')).toBeVisible();
		await expect.element(page.getByText(/Only accounts with a special permission/)).toBeVisible();
		expect(page.getByRole('link', { name: 'Manage protection' }).elements()).toEqual([]);
		expect(document.documentElement.scrollWidth).toBe(320);
	});

	it('links to the console for accounts that may protect articles', async () => {
		await openTabs(1280, {
			[`GET ${PATH}`]: protect(true),
			'GET /api/v1/account/permissions': answerPermissions(['articles.protect'])
		});

		await expect.element(page.getByText(/Your account can still publish changes/)).toBeVisible();
		await expect
			.element(page.getByRole('link', { name: 'Manage protection' }))
			.toHaveAttribute('href', '/console/protection/en:granite');
	});

	it('offers protecting an unprotected article once the permissions are known', async () => {
		const calls = await openTabs(1280, {
			[`GET ${PATH}`]: () => Response.json({ protection: null, can_edit: true }),
			'GET /api/v1/account/permissions': answerPermissions(['articles.protect'])
		});
		await new Promise((resolve) => setTimeout(resolve, 100));
		expect(page.getByRole('link', { name: 'Protect article' }).elements()).toEqual([]);
		expect(calls.map(({ path }) => path)).not.toContain('/api/v1/account/permissions');

		await page.elementLocator(query('.account-menu .trigger')).click();
		await expect
			.element(page.getByRole('link', { name: 'Protect article' }))
			.toHaveAttribute('href', '/console/protection/en:granite');
	});

	it('offers no protection to accounts without the permission', async () => {
		await openTabs(1280, {
			[`GET ${PATH}`]: () => Response.json({ protection: null, can_edit: true }),
			'GET /api/v1/account/permissions': answerPermissions(['reports.manage'])
		});
		await page.elementLocator(query('.account-menu .trigger')).click();
		await vi.waitFor(() =>
			expect(query('.account-menu [role="menu"]').checkVisibility()).toBe(true)
		);
		expect(page.getByRole('link', { name: 'Protect article' }).elements()).toEqual([]);
	});

	it.each([
		['an unprotected article', () => Response.json({ protection: null, can_edit: true })],
		['an API without protection', () => answerError(404, 'not_found')]
	])('shows nothing for %s and asks for no permissions', async (_, answer) => {
		const calls = await openTabs(1280, { [`GET ${PATH}`]: answer });
		await new Promise((resolve) => setTimeout(resolve, 100));

		expect(document.querySelector('.protection')).toBeNull();
		expect(calls.map(({ path }) => path)).not.toContain('/api/v1/account/permissions');
	});
});
