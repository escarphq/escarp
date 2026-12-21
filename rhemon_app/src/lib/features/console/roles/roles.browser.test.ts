// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import { closePage, query } from '#lib/testing/page-harness.ts';
import { openConsolePage } from '../testing/console-page.ts';
import {
	answerError,
	answerPermissions,
	CSRF_TOKEN,
	installFakeApi,
	listWrites,
	type ApiAnswer,
	type ApiCall
} from '../testing/fake-api.ts';
import RoleCreate from './RoleCreate.svelte';
import RoleEditor from './RoleEditor.svelte';

const ROLE_ID = '0198f2d0-0000-7000-8000-000000000101';
const ROLE_PATH = `/api/v1/roles/${ROLE_ID}`;
const CATALOG = [
	'audit_log.read',
	'media.remove',
	'reports.manage',
	'roles.assign',
	'roles.manage'
];

const { goto } = vi.hoisted(() => ({ goto: vi.fn(() => Promise.resolve()) }));

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));
vi.mock('$app/navigation', () => ({
	goto,
	afterNavigate: () => {},
	beforeNavigate: () => {},
	onNavigate: () => {}
}));

let permissions: string[];
let calls: ApiCall[];

function answerRole(): Response {
	return Response.json({ role: { id: ROLE_ID, name: 'Reviewers', permissions } });
}

function serve(own: string[], answers: Record<string, ApiAnswer> = {}): void {
	calls = installFakeApi({
		'GET /api/v1/account/permissions': answerPermissions(own),
		'GET /api/v1/permissions': () =>
			Response.json({ permissions: CATALOG.map((key) => ({ key, description: 'Server text.' })) }),
		[`GET ${ROLE_PATH}`]: answerRole,
		...answers
	});
}

async function openEditor(width = 1280): Promise<void> {
	await openConsolePage(width, RoleEditor, { roleId: ROLE_ID });
	await expect.element(page.getByRole('heading', { name: 'Reviewers' })).toBeVisible();
}

beforeEach(() => {
	permissions = ['reports.manage'];
	goto.mockClear();
});

afterEach(closePage);

describe('creating a role', () => {
	it('offers only permissions the account has and creates the role', async () => {
		serve(['roles.manage', 'reports.manage'], {
			'POST /api/v1/roles': () =>
				Response.json(
					{ role: { id: ROLE_ID, name: 'Reviewers', permissions: ['reports.manage'] } },
					{ status: 201 }
				)
		});
		await openConsolePage(1280, RoleCreate, {});

		await expect.element(page.getByRole('checkbox', { name: /Remove media/ })).toBeDisabled();
		await userEvent.fill(page.getByLabelText('Name of the role'), ' Reviewers ');
		await userEvent.click(page.getByRole('checkbox', { name: /Process reports/ }));
		await userEvent.click(page.getByRole('button', { name: 'Create role' }));

		await vi.waitFor(() => expect(goto).toHaveBeenCalledWith(`/console/roles/${ROLE_ID}`));
		expect(listWrites(calls)).toEqual([
			{
				method: 'POST',
				path: '/api/v1/roles',
				csrfToken: CSRF_TOKEN,
				body: { name: 'Reviewers', permissions: ['reports.manage'] }
			}
		]);
	});

	it('shows a taken name at the field', async () => {
		serve(['roles.manage'], {
			'POST /api/v1/roles': () => answerError(409, 'role_name_taken')
		});
		await openConsolePage(320, RoleCreate, {});

		await userEvent.fill(page.getByLabelText('Name of the role'), 'Reviewers');
		await userEvent.click(page.getByRole('button', { name: 'Create role' }));

		await expect.element(page.getByText(/Another role already has this name/)).toBeVisible();
		expect(document.activeElement?.getAttribute('aria-invalid')).toBe('true');
		expect(document.documentElement.scrollWidth).toBe(320);
	});
});

describe('changing a role', () => {
	it('adds a permission and shows the new state', async () => {
		serve(['roles.manage', 'reports.manage', 'media.remove'], {
			[`PUT ${ROLE_PATH}/permissions/media.remove`]: () => {
				permissions = ['media.remove', 'reports.manage'];
				return new Response(null, { status: 204 });
			}
		});
		await openEditor();

		await userEvent.click(page.getByRole('button', { name: 'Add permission: Remove media' }));

		await expect.element(page.getByText('Permission added: Remove media.')).toBeVisible();
		await expect
			.element(page.getByRole('button', { name: 'Remove permission: Remove media' }))
			.toBeEnabled();
		await expect
			.element(page.getByRole('button', { name: 'Add permission: Assign roles' }))
			.toBeDisabled();
	});

	it('explains a refusal because of a more privileged holder', async () => {
		serve(['roles.manage', 'reports.manage'], {
			[`DELETE ${ROLE_PATH}/permissions/reports.manage`]: () =>
				answerError(403, 'permission_denied')
		});
		await openEditor(320);

		await userEvent.click(page.getByRole('button', { name: 'Remove permission: Process reports' }));

		await expect.element(page.getByText(/an account with this role has permissions/)).toBeVisible();
		await expect
			.element(page.getByRole('button', { name: 'Remove permission: Process reports' }))
			.toBeEnabled();
		expect(document.documentElement.scrollWidth).toBe(320);
	});

	it('locks a role beyond the permissions of the account', async () => {
		permissions = ['media.remove', 'reports.manage'];
		serve(['roles.manage', 'reports.manage']);
		await openEditor();

		await expect.element(page.getByText('You cannot change this role')).toBeVisible();
		await expect
			.element(page.getByText(/permissions that you do not have: Remove media/))
			.toBeVisible();
		for (const name of ['Delete role', 'Rename', 'Remove permission: Process reports']) {
			await expect.element(page.getByRole('button', { name, exact: true })).toBeDisabled();
		}
	});

	it('names the consequence before deleting and keeps the role when refused', async () => {
		let last = true;
		serve(['roles.manage', 'reports.manage'], {
			[`DELETE ${ROLE_PATH}`]: () =>
				last ? answerError(409, 'last_administrator') : new Response(null, { status: 204 })
		});
		await openEditor();

		await userEvent.click(page.getByRole('button', { name: 'Delete role' }));
		const dialog = page.getByRole('dialog');
		await expect.element(dialog.getByText(/Process reports\. This cannot be undone/)).toBeVisible();
		expect(listWrites(calls)).toEqual([]);

		await userEvent.click(dialog.getByRole('button', { name: 'Delete role' }));
		await expect.element(dialog.getByText(/at least one account must keep/)).toBeVisible();

		last = false;
		await userEvent.click(dialog.getByRole('button', { name: 'Delete role' }));
		await expect.element(page.getByText('The role Reviewers was deleted.')).toBeVisible();
		expect(document.querySelector('dialog[open]')).toBeNull();
		expect(query('.panel').textContent).not.toContain('Included');
	});
});
