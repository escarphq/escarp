// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import { page as appPage } from '$app/state';
import { closePage } from '#lib/testing/page-harness.ts';
import AccountDetails from '../identities/AccountDetails.svelte';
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
import AdmissionsOverview from './AdmissionsOverview.svelte';

const GRACE_ID = '0198f2d0-0000-7000-8000-000000000601';
const LIST_PATH = '/api/v1/instance/admissions';
const GRACE_PATH = `${LIST_PATH}/${GRACE_ID}`;
const PENDING_PATH = `${LIST_PATH}/pending`;
const SUMMARY_PATH = `${LIST_PATH}/summary`;

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

let calls: ApiCall[];
let admissions: Record<string, unknown>[];
let waiting: Record<string, unknown>[];

function createPendingAccount(changes: Record<string, unknown> = {}) {
	return {
		id: GRACE_ID,
		username: 'grace',
		display_name: 'Grace Hopper',
		registered_at: '2026-12-19T10:00:00Z',
		verified_at: '2026-12-19T10:05:00Z',
		restricted: null,
		...changes
	};
}

function createAdmission(changes: Record<string, unknown> = {}) {
	return {
		account: { id: GRACE_ID, username: 'grace' },
		source: 'invitation',
		invitation_id: '0198f2d0-0000-7000-8000-000000000501',
		granted_by: null,
		granted_at: '2026-12-20T10:00:00Z',
		...changes
	};
}

const GRACE = {
	id: GRACE_ID,
	username: 'grace',
	display_name: 'Grace',
	kind: 'user',
	verified: true,
	restricted: null
};

function serve(answers: Record<string, ApiAnswer> = {}): void {
	calls = installFakeApi({
		'GET /api/v1/account/permissions': answerPermissions(['accounts.admit']),
		'GET /api/v1/identities': () => Response.json({ identities: [GRACE] }),
		[`GET ${LIST_PATH}`]: () => Response.json({ admissions, next_cursor: null }),
		[`GET ${GRACE_PATH}`]: () => Response.json({ admission: admissions[0] ?? null }),
		[`GET ${PENDING_PATH}`]: () => Response.json({ accounts: waiting, next_cursor: null }),
		[`GET ${SUMMARY_PATH}`]: () =>
			Response.json({ admitted: admissions.length, waiting: waiting.length }),
		...answers
	});
}

beforeEach(() => {
	admissions = [];
	waiting = [];
	appPage.data = { instance: { access: 'private', registration: 'invitation_only' } };
});

afterEach(closePage);

describe('admissions', () => {
	it('admits an account by its username', async () => {
		serve({
			[`PUT ${GRACE_PATH}`]: () => {
				admissions = [
					createAdmission({
						source: 'administrator',
						granted_by: { id: OWN_ACCOUNT_ID, username: 'ada' }
					})
				];
				return Response.json({ admission: admissions[0] }, { status: 201 });
			}
		});
		await openConsolePage(1280, AdmissionsOverview, {});
		await expect.element(page.getByText('No account is admitted yet.')).toBeVisible();

		await userEvent.fill(page.getByLabelText('Username', { exact: true }), '@grace');
		await userEvent.click(page.getByRole('button', { name: 'Admit account' }));

		await expect.element(page.getByText('grace is admitted.')).toBeVisible();
		await expect.element(page.getByRole('link', { name: 'grace' })).toBeVisible();
		expect(listWrites(calls)).toEqual([
			{ method: 'PUT', path: GRACE_PATH, csrfToken: CSRF_TOKEN, body: undefined }
		]);
	});

	it('explains that unconfirmed accounts cannot be admitted', async () => {
		serve({ [`PUT ${GRACE_PATH}`]: () => answerError(409, 'account_not_eligible') });
		await openConsolePage(390, AdmissionsOverview, {});
		await userEvent.fill(page.getByLabelText('Username', { exact: true }), 'grace');
		await userEvent.click(page.getByRole('button', { name: 'Admit account' }));

		await expect
			.element(page.getByLabelText('Username', { exact: true }))
			.toHaveAccessibleDescription(/confirmed email address/);
		expect(document.documentElement.scrollWidth).toBe(390);
	});

	it('withdraws an admission after a confirmation and explains refusals', async () => {
		admissions = [createAdmission()];
		let answer: ApiAnswer = () => answerError(409, 'last_administrator');
		serve({ [`DELETE ${GRACE_PATH}`]: (call) => answer(call) });
		await openConsolePage(1280, AdmissionsOverview, {});
		await userEvent.click(page.getByRole('button', { name: 'Withdraw admission' }));
		const dialog = page.getByRole('dialog');
		await expect.element(dialog).toHaveAccessibleDescription(/stays signed in/);

		await userEvent.click(dialog.getByRole('button', { name: 'Withdraw admission' }));
		await expect
			.element(dialog.getByText(/No other admitted, unrestricted account/i))
			.toBeVisible();

		answer = () => {
			admissions = [];
			return new Response(null, { status: 204 });
		};
		await userEvent.click(dialog.getByRole('button', { name: 'Withdraw admission' }));
		await expect.element(page.getByText('The admission of grace was withdrawn.')).toBeVisible();
		await expect.element(page.getByText('No account is admitted yet.')).toBeVisible();
	});

	it('does not offer to withdraw the own admission', async () => {
		admissions = [createAdmission({ account: { id: OWN_ACCOUNT_ID, username: 'ada' } })];
		serve();
		await openConsolePage(1280, AdmissionsOverview, {});

		await expect.element(page.getByRole('link', { name: 'ada' })).toBeVisible();
		expect(page.getByRole('button', { name: 'Withdraw admission' }).elements()).toEqual([]);
	});

	it('says when admissions have no effect yet', async () => {
		appPage.data = { instance: { access: 'public', registration: 'open' } };
		serve();
		await openConsolePage(1280, AdmissionsOverview, {});

		await expect.element(page.getByText('Rhemon is public')).toBeVisible();
	});
});

describe('admission of an account', () => {
	it('shows the admission and admits from the account page', async () => {
		serve({
			[`PUT ${GRACE_PATH}`]: () => {
				admissions = [createAdmission({ source: 'administrator' })];
				return Response.json({ admission: admissions[0] }, { status: 201 });
			}
		});
		await openConsolePage(1280, AccountDetails, { username: 'grace' });

		await expect.element(page.getByText('This account is not admitted.')).toBeVisible();
		await userEvent.click(page.getByRole('button', { name: 'Admit account' }));

		await expect.element(page.getByText('This account is admitted.')).toBeVisible();
		await expect.element(page.getByText('Admitted through')).toBeVisible();
	});

	it('hides the admission without the permission', async () => {
		calls = installFakeApi({
			'GET /api/v1/account/permissions': answerPermissions(['accounts.restrict']),
			'GET /api/v1/identities': () => Response.json({ identities: [GRACE] }),
			[`GET /api/v1/identities/${GRACE_ID}/restrictions`]: () =>
				Response.json({ restrictions: [], next_cursor: null })
		});
		await openConsolePage(1280, AccountDetails, { username: 'grace' });

		await expect.element(page.getByRole('heading', { name: 'Restrictions' })).toBeVisible();
		expect(page.getByRole('heading', { name: 'Admission' }).elements()).toEqual([]);
		expect(calls.some(({ path }) => path.startsWith(LIST_PATH))).toBe(false);
	});
});

describe('accounts waiting for admission', () => {
	it('admits a waiting account and refreshes the lists and counts', async () => {
		waiting = [createPendingAccount()];
		serve({
			[`PUT ${GRACE_PATH}`]: () => {
				waiting = [];
				admissions = [createAdmission({ source: 'administrator' })];
				return Response.json({ admission: admissions[0] }, { status: 201 });
			}
		});
		await openConsolePage(1280, AdmissionsOverview, {});
		const section = page.getByRole('region', { name: 'Waiting for admission' });
		await expect.element(section.getByText('0 accounts admitted · 1 waiting')).toBeVisible();
		await expect.element(section.getByText('Grace Hopper')).toBeVisible();

		await userEvent.click(section.getByRole('button', { name: 'Admit account: grace' }));

		await expect.element(page.getByText('grace is admitted.')).toBeVisible();
		await expect.element(section.getByText('No account is waiting for admission.')).toBeVisible();
		await expect.element(section.getByText('1 account admitted · 0 waiting')).toBeVisible();
		await vi.waitFor(() =>
			expect(document.activeElement?.textContent).toBe('Waiting for admission')
		);
		expect(listWrites(calls)).toEqual([
			{ method: 'PUT', path: GRACE_PATH, csrfToken: CSRF_TOKEN, body: undefined }
		]);
	});

	it('filters by username and shows a restriction only when it is known', async () => {
		waiting = [
			createPendingAccount(),
			createPendingAccount({ id: 'other', username: 'mallory', restricted: true })
		];
		serve();
		await openConsolePage(390, AdmissionsOverview, {});
		const section = page.getByRole('region', { name: 'Waiting for admission' });
		await expect.element(section.getByText('Restricted')).toBeVisible();
		expect(section.getByText('Restricted').elements()).toHaveLength(1);

		await userEvent.fill(section.getByLabelText('Username starts with'), '@gr');
		await userEvent.click(section.getByRole('button', { name: 'Search' }));

		await vi.waitFor(() =>
			expect(calls.map(({ path }) => path)).toContain(`${PENDING_PATH}?limit=25&username=gr`)
		);
		expect(document.documentElement.scrollWidth).toBe(390);
	});

	it('explains a refusal and reloads the waiting accounts', async () => {
		waiting = [createPendingAccount()];
		serve({ [`PUT ${GRACE_PATH}`]: () => answerError(409, 'account_not_eligible') });
		await openConsolePage(1280, AdmissionsOverview, {});
		const section = page.getByRole('region', { name: 'Waiting for admission' });
		await userEvent.click(section.getByRole('button', { name: 'Admit account: grace' }));

		await expect.element(section.getByText(/Bots cannot be admitted/)).toBeVisible();
		await vi.waitFor(() =>
			expect(calls.filter(({ path }) => path.startsWith(PENDING_PATH))).toHaveLength(2)
		);
	});
});
