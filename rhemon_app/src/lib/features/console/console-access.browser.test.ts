// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import { closePage, openPage, query } from '#lib/testing/page-harness.ts';
import ConsolePage from './console-page.fixture.svelte';

const ACCOUNT_ID = '0198f2d0-0000-7000-8000-000000000030';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

let permissionRequests = 0;

function serveAccount(readPermissions: () => Response): void {
	permissionRequests = 0;
	vi.stubGlobal('fetch', (input: RequestInfo | URL) => {
		const path = input instanceof Request ? input.url : String(input);
		if (path === '/api/v1/account/permissions') {
			permissionRequests += 1;
			return Promise.resolve(readPermissions());
		}
		return Promise.resolve(
			Response.json({
				account: { id: ACCOUNT_ID, username: 'ada', display_name: 'Ada', default_avatar_color: 1 }
			})
		);
	});
}

function grant(permissions: string[]): Response {
	return Response.json({ roles: [{ id: ACCOUNT_ID, name: 'Reviewer' }], permissions });
}

function refuse(): Response {
	return Response.json({ error: { code: 'internal_error', message: '' } }, { status: 500 });
}

afterEach(closePage);

describe('the console', () => {
	it('lists the areas the account may use', async () => {
		serveAccount(() => grant(['reports.manage']));
		await openPage(1280, ConsolePage, {});
		await expect.element(page.getByText('Your roles: Reviewer')).toBeVisible();
		expect(query('nav[aria-label="Console areas"]').textContent).toContain('Reports');
	});

	it('lists the moderation and system areas with their permissions', async () => {
		serveAccount(() =>
			grant(['bots.manage', 'discussions.moderate', 'media.remove', 'system.view'])
		);
		await openPage(1280, ConsolePage, {});
		await expect.element(page.getByText('Your roles: Reviewer')).toBeVisible();
		const areas = query('nav[aria-label="Console areas"]').textContent;
		for (const area of ['Comments', 'Media', 'Bots', 'System']) expect(areas).toContain(area);
		expect(areas).not.toContain('Reports');
	});

	it('refuses an account without any console permission', async () => {
		serveAccount(() => grant(['articles.edit_protected']));
		await openPage(320, ConsolePage, {});
		await expect.element(page.getByText('No access')).toBeVisible();
		expect(document.querySelector('nav[aria-label="Console areas"]')).toBeNull();
		expect(document.documentElement.scrollWidth).toBe(320);
	});

	it('offers a retry when the permissions cannot be loaded', async () => {
		let failing = true;
		serveAccount(() => (failing ? refuse() : grant(['reports.manage'])));
		await openPage(1280, ConsolePage, {});
		await expect.element(page.getByText('Your permissions could not be loaded')).toBeVisible();
		expect(permissionRequests).toBe(1);
		failing = false;
		await userEvent.click(page.getByRole('button', { name: 'Try again' }));
		await expect.element(page.getByText('Your roles: Reviewer')).toBeVisible();
	});
});

describe('the account menu', () => {
	it('asks once per opening and links to the console only with a permission', async () => {
		serveAccount(refuse);
		await openPage(1280, ConsolePage, {});
		await expect.element(page.getByText('Your permissions could not be loaded')).toBeVisible();
		await userEvent.click(page.getByRole('button', { name: /ada/ }));
		await vi.waitFor(() => expect(permissionRequests).toBe(2));
		await new Promise((resolve) => setTimeout(resolve, 200));
		expect(permissionRequests).toBe(2);
		expect(query('[role="menu"]').textContent).not.toContain('Console');
	});

	it('links to the console', async () => {
		serveAccount(() => grant(['reports.manage']));
		await openPage(1280, ConsolePage, {});
		await userEvent.click(page.getByRole('button', { name: /ada/ }));
		await expect.element(page.getByRole('menuitem', { name: 'Console' })).toBeVisible();
	});
});
