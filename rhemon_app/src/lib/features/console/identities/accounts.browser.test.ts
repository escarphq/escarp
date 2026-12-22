// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import { page as appPage } from '$app/state';
import { closePage, query } from '#lib/testing/page-harness.ts';
import { openConsolePage } from '../testing/console-page.ts';
import {
	answerError,
	answerPermissions,
	CSRF_TOKEN,
	installFakeApi,
	listWrites,
	OWN_ACCOUNT_ID,
	type ApiAnswer,
	type ApiCall
} from '../testing/fake-api.ts';
import AccountDetails from './AccountDetails.svelte';
import AccountsOverview from './AccountsOverview.svelte';

const MALLORY_ID = '0198f2d0-0000-7000-8000-000000000201';
const RESTRICTION_ID = '0198f2d0-0000-7000-8000-000000000301';
const RESTRICTIONS_PATH = `/api/v1/identities/${MALLORY_ID}/restrictions`;
const ROLES_PATH = `/api/v1/identities/${MALLORY_ID}/roles`;
const REVIEWERS = { id: 'r1', name: 'Reviewers', permissions: ['reports.manage'] };
const STEWARDS = { id: 'r2', name: 'Stewards', permissions: ['roles.manage'] };

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

let calls: ApiCall[];
let restrictions: Record<string, unknown>[];
let heldRoles: { id: string; name: string }[];

function describeIdentity(username: string, id = MALLORY_ID) {
	return {
		id,
		username,
		display_name: 'Mallory',
		kind: 'user',
		verified: true,
		restricted: restrictions.some(({ state }) => state === 'active'),
		created_at: '2026-12-01T08:00:00Z'
	};
}

let listed: Record<string, unknown>[];

function answerIdentities(found: () => Record<string, unknown>[]): ApiAnswer {
	return ({ path }) =>
		path.includes('query=')
			? Response.json({ identities: found(), next_cursor: null })
			: Response.json({ identities: listed, next_cursor: null });
}

function createRestriction(changes: Record<string, unknown> = {}) {
	return {
		id: RESTRICTION_ID,
		identity: { id: MALLORY_ID, username: 'mallory' },
		reason: 'Repeated vandalism',
		internal_note: 'Case 12',
		created_by: { id: OWN_ACCOUNT_ID, username: 'ada' },
		created_at: '2026-12-20T10:00:00Z',
		expires_at: null,
		ended_at: null,
		ended_by: null,
		end_note: null,
		state: 'active',
		...changes
	};
}

function serve(own: string[], answers: Record<string, ApiAnswer> = {}): void {
	calls = installFakeApi({
		'GET /api/v1/account/permissions': answerPermissions(own),
		'GET /api/v1/identities': answerIdentities(() => [describeIdentity('mallory')]),
		[`GET /api/v1/identities/${MALLORY_ID}`]: () => Response.json(describeIdentity('mallory')),
		[`GET ${RESTRICTIONS_PATH}`]: () => Response.json({ restrictions, next_cursor: null }),
		'GET /api/v1/roles': () => Response.json({ roles: [REVIEWERS, STEWARDS] }),
		[`GET ${ROLES_PATH}`]: () => Response.json({ roles: heldRoles }),
		...answers
	});
}

function readFutureInput(days: number): string {
	const moment = new Date();
	moment.setDate(moment.getDate() + days);
	const pad = (value: number) => String(value).padStart(2, '0');
	return `${moment.getFullYear()}-${pad(moment.getMonth() + 1)}-${pad(moment.getDate())}T18:00`;
}

beforeEach(() => {
	restrictions = [];
	heldRoles = [];
	listed = [];
});

afterEach(closePage);

describe('restricting an account', () => {
	it('restricts until an exact end and shows the new state', async () => {
		serve(['accounts.restrict'], {
			[`POST ${RESTRICTIONS_PATH}`]: () => {
				restrictions = [createRestriction()];
				return Response.json(createRestriction(), { status: 201 });
			}
		});
		await openConsolePage(1280, AccountDetails, { username: 'mallory' });
		await userEvent.click(page.getByRole('button', { name: 'Restrict account' }));
		await vi.waitFor(() => expect(document.activeElement).toBe(query('form select')));

		await userEvent.selectOptions(page.getByLabelText('Duration'), 'exact');
		await expect.element(page.getByText(/Time in your time zone: /)).toBeVisible();
		await userEvent.click(page.getByRole('button', { name: 'Restrict account' }));
		await expect.element(page.getByText(/Enter a complete date and time/)).toBeVisible();
		await expect.element(page.getByText(/Enter a reason/)).toBeVisible();
		expect(listWrites(calls)).toEqual([]);

		const end = readFutureInput(3);
		await userEvent.fill(page.getByLabelText('End date and time'), end);
		await userEvent.fill(page.getByLabelText('Reason'), 'Repeated vandalism');
		await userEvent.fill(page.getByLabelText('Internal note (optional)'), 'Case 12');
		await userEvent.click(page.getByRole('button', { name: 'Restrict account' }));

		await expect.element(page.getByText('mallory is now restricted.')).toBeVisible();
		await expect.element(page.getByRole('button', { name: 'Lift restriction' })).toBeVisible();
		await expect.element(page.getByText('Reason shown to the account')).toBeVisible();
		expect(listWrites(calls)).toEqual([
			{
				method: 'POST',
				path: RESTRICTIONS_PATH,
				csrfToken: CSRF_TOKEN,
				body: {
					reason: 'Repeated vandalism',
					internal_note: 'Case 12',
					expires_at: new Date(end).toISOString()
				}
			}
		]);
	});

	it('keeps the form and explains a refusal', async () => {
		serve(['accounts.restrict'], {
			[`POST ${RESTRICTIONS_PATH}`]: () => answerError(403, 'permission_denied')
		});
		await openConsolePage(320, AccountDetails, { username: 'mallory' });
		await userEvent.click(page.getByRole('button', { name: 'Restrict account' }));
		await userEvent.fill(page.getByLabelText('Reason'), 'Repeated vandalism');
		await userEvent.click(page.getByRole('button', { name: 'Restrict account' }));

		await expect.element(page.getByText(/permissions that you do not have/)).toBeVisible();
		await expect.element(page.getByLabelText('Reason')).toHaveValue('Repeated vandalism');
		expect(document.documentElement.scrollWidth).toBe(320);
	});

	it('does not offer to restrict the own account', async () => {
		serve(['accounts.restrict'], {
			'GET /api/v1/identities': answerIdentities(() => [describeIdentity('ada', OWN_ACCOUNT_ID)]),
			[`GET /api/v1/identities/${OWN_ACCOUNT_ID}/restrictions`]: () =>
				Response.json({ restrictions: [], next_cursor: null })
		});
		await openConsolePage(1280, AccountDetails, { username: 'ada' });

		await expect.element(page.getByText('You cannot restrict your own account.')).toBeVisible();
		await expect.element(page.getByText('This account has never been restricted.')).toBeVisible();
		expect(page.getByRole('button', { name: 'Restrict account' }).elements()).toEqual([]);
	});
});

describe('lifting a restriction', () => {
	it('lifts it with an internal note and moves the focus back', async () => {
		restrictions = [createRestriction()];
		serve(['accounts.restrict'], {
			[`POST /api/v1/restrictions/${RESTRICTION_ID}/lift`]: () => {
				restrictions = [
					createRestriction({
						state: 'lifted',
						ended_at: '2026-12-21T10:00:00Z',
						ended_by: { id: OWN_ACCOUNT_ID, username: 'ada' },
						end_note: 'Apologized'
					})
				];
				return Response.json(restrictions[0]);
			}
		});
		await openConsolePage(320, AccountDetails, { username: 'mallory' });
		await userEvent.click(page.getByRole('button', { name: 'Lift restriction' }));
		const dialog = page.getByRole('dialog');
		await userEvent.fill(dialog.getByLabelText('Internal note (optional)'), ' Apologized ');
		await userEvent.click(dialog.getByRole('button', { name: 'Lift restriction' }));

		await expect.element(page.getByText('The restriction of mallory was lifted.')).toBeVisible();
		await expect.element(page.getByText('Internal note on lifting')).toBeVisible();
		await vi.waitFor(() => expect(document.activeElement?.textContent).toBe('Restrictions'));
		expect(listWrites(calls).at(0)?.body).toEqual({ internal_note: 'Apologized' });
		expect(document.documentElement.scrollWidth).toBe(320);
	});
});

describe('roles of an account', () => {
	it('assigns only roles within the own permissions', async () => {
		serve(['roles.assign', 'reports.manage'], {
			[`PUT ${ROLES_PATH}/r1`]: () => {
				heldRoles = [{ id: 'r1', name: 'Reviewers' }];
				return new Response(null, { status: 204 });
			}
		});
		await openConsolePage(1280, AccountDetails, { username: 'mallory' });

		await expect.element(page.getByText(/1 more role is not offered/)).toBeVisible();
		await userEvent.selectOptions(page.getByLabelText('Add a role'), 'Reviewers');
		await userEvent.click(page.getByRole('button', { name: 'Assign role' }));

		await expect.element(page.getByText('mallory now has the role Reviewers.')).toBeVisible();
		await expect
			.element(page.getByRole('button', { name: 'Remove role: Reviewers' }))
			.toBeVisible();
	});

	it('explains why the last administrator keeps a role', async () => {
		heldRoles = [{ id: 'r1', name: 'Reviewers' }];
		serve(['roles.assign', 'reports.manage'], {
			[`DELETE ${ROLES_PATH}/r1`]: () => answerError(409, 'last_administrator')
		});
		await openConsolePage(1280, AccountDetails, { username: 'mallory' });
		await userEvent.click(page.getByRole('button', { name: 'Remove role: Reviewers' }));

		await expect.element(page.getByText(/at least one account must keep/)).toBeVisible();
		await expect
			.element(page.getByRole('button', { name: 'Remove role: Reviewers' }))
			.toBeVisible();
	});
});

describe('the accounts area', () => {
	it('finds accounts and pages through restrictions', async () => {
		serve(['accounts.restrict'], {
			'GET /api/v1/restrictions': ({ path }) => {
				const second = path.includes('cursor=next');
				return Response.json({
					restrictions: [
						createRestriction({
							id: second ? 'second' : 'first',
							identity: { id: MALLORY_ID, username: second ? 'trudy' : 'mallory' }
						})
					],
					next_cursor: second ? null : 'next'
				});
			}
		});
		await openConsolePage(320, AccountsOverview, {});

		await userEvent.fill(page.getByLabelText('Username'), '@mal');
		await userEvent.click(page.getByRole('button', { name: 'Search accounts' }));
		await expect.element(page.getByText('1 account found')).toBeVisible();
		expect(calls.map(({ path }) => path)).toContain('/api/v1/identities?query=mal&limit=20');

		await userEvent.click(page.getByRole('button', { name: 'Show more' }));
		await expect.element(page.getByRole('link', { name: 'trudy' })).toBeVisible();
		await vi.waitFor(() => expect(document.activeElement?.textContent).toContain('trudy'));
		expect(page.getByRole('button', { name: 'Show more' }).elements()).toEqual([]);
		expect(document.documentElement.scrollWidth).toBe(320);
	});

	it('finds accounts whose restriction is hidden from the caller', async () => {
		serve(['roles.assign'], {
			'GET /api/v1/identities': answerIdentities(() => [
				{ ...describeIdentity('mallory'), restricted: null }
			])
		});
		await openConsolePage(1280, AccountsOverview, {});
		await userEvent.fill(page.getByLabelText('Username'), 'mal');
		await userEvent.click(page.getByRole('button', { name: 'Search accounts' }));
		await expect.element(page.getByText('1 account found')).toBeVisible();
		await expect.element(page.getByRole('link', { name: 'mallory' })).toBeVisible();
		expect(page.getByText('Restricted', { exact: true }).elements()).toEqual([]);
	});

	it('can be retried when the search fails', async () => {
		serve(['roles.assign'], { 'GET /api/v1/identities': () => answerError(500, 'internal_error') });
		await openConsolePage(1280, AccountsOverview, {});
		await userEvent.click(page.getByRole('button', { name: 'Search accounts' }));
		await expect.element(page.getByText(/Enter the beginning of a username/)).toBeVisible();

		await userEvent.fill(page.getByLabelText('Username'), 'mal');
		await userEvent.click(page.getByRole('button', { name: 'Search accounts' }));
		await expect.element(page.getByText('The search did not work')).toBeVisible();
		expect(calls.some(({ path }) => path.startsWith('/api/v1/restrictions'))).toBe(false);
	});
});

describe('the list of all accounts', () => {
	it('lists accounts newest first and pages through them', async () => {
		serve(['accounts.admit'], {
			'GET /api/v1/identities': ({ path }) => {
				const second = path.includes('cursor=next');
				return Response.json({
					identities: [
						{
							...describeIdentity(second ? 'grace' : 'linus', second ? 'g' : 'l'),
							kind: second ? 'bot' : 'user',
							restricted: null
						}
					],
					next_cursor: second ? null : 'next'
				});
			}
		});
		await openConsolePage(320, AccountsOverview, {});
		const section = page.getByRole('region', { name: 'All accounts' });

		await expect.element(section.getByRole('link', { name: 'linus' })).toBeVisible();
		await userEvent.click(section.getByRole('button', { name: 'Show more' }));
		await expect.element(section.getByRole('link', { name: 'grace' })).toBeVisible();
		await expect.element(section.getByText('Bot', { exact: true })).toBeVisible();
		expect(calls.map(({ path }) => path)).toEqual(
			expect.arrayContaining([
				'/api/v1/identities?limit=25',
				'/api/v1/identities?limit=25&cursor=next'
			])
		);
		expect(document.documentElement.scrollWidth).toBe(320);
	});

	it('is not requested without a permission for accounts', async () => {
		const route = appPage.route;
		appPage.route = { id: '/console/accounts' };
		try {
			serve(['system.view']);
			await openConsolePage(1280, AccountsOverview, {});

			await expect.element(page.getByText('No access')).toBeVisible();
			expect(calls.some(({ path }) => path.startsWith('/api/v1/identities'))).toBe(false);
		} finally {
			appPage.route = route;
		}
	});
});
