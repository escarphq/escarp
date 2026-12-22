// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import { closePage } from '#lib/testing/page-harness.ts';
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
import InvitationsOverview from './InvitationsOverview.svelte';

const INVITATION_ID = '0198f2d0-0000-7000-8000-000000000501';
const LIST_PATH = '/api/v1/instance/invitations';
const CODE = 'RHMN-0123A-BCDEF-GHJKM-NPQRS';
const LINK = `https://rhemon.example/invite#code=${CODE}`;

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

let calls: ApiCall[];
let invitations: Record<string, unknown>[];

function createInvitation(changes: Record<string, unknown> = {}) {
	return {
		id: INVITATION_ID,
		kind: 'personal',
		status: 'active',
		email: 'grace@example.org',
		note: 'Alpha tester',
		created_at: '2026-12-20T10:00:00Z',
		created_by: { id: OWN_ACCOUNT_ID, username: 'ada' },
		expires_at: '2027-01-19T10:00:00Z',
		redeemed_at: null,
		account: null,
		revoked_at: null,
		revoked_by: null,
		personal_data_erased_at: null,
		...changes
	};
}

function serve(answers: Record<string, ApiAnswer> = {}): void {
	calls = installFakeApi({
		'GET /api/v1/account/permissions': answerPermissions(['invitations.manage']),
		[`GET ${LIST_PATH}`]: () => Response.json({ invitations, next_cursor: null }),
		...answers
	});
}

beforeEach(() => {
	invitations = [];
});

afterEach(closePage);

describe('invitations', () => {
	it('lists invitations and filters them by status', async () => {
		invitations = [createInvitation()];
		serve();
		await openConsolePage(1280, InvitationsOverview, {});

		await expect.element(page.getByText('grace@example.org')).toBeVisible();
		await expect.element(page.getByText('Alpha tester')).toBeVisible();
		await userEvent.selectOptions(page.getByLabelText('Status'), 'revoked');

		await vi.waitFor(() => expect(calls.at(-1)?.path).toBe(`${LIST_PATH}?limit=25&status=revoked`));
	});

	it('creates a personal invitation and shows the code only once', async () => {
		serve({
			[`POST ${LIST_PATH}`]: () => {
				invitations = [createInvitation({ note: null })];
				return Response.json(
					{ invitation: invitations[0], code: CODE, link: LINK },
					{ status: 201 }
				);
			}
		});
		await openConsolePage(1280, InvitationsOverview, {});
		await expect.element(page.getByText('No invitation has been created yet.')).toBeVisible();
		await userEvent.click(page.getByRole('button', { name: 'Create invitation' }));
		const dialog = page.getByRole('dialog');

		await userEvent.click(dialog.getByRole('button', { name: 'Create invitation' }));
		await expect
			.element(dialog.getByLabelText('Email address'))
			.toHaveAccessibleDescription(/Enter a valid email address\./);
		expect(listWrites(calls)).toEqual([]);

		await userEvent.fill(dialog.getByLabelText('Email address'), ' grace@example.org ');
		await userEvent.selectOptions(dialog.getByLabelText('Valid for'), 'unlimited');
		await userEvent.click(dialog.getByRole('button', { name: 'Create invitation' }));

		await expect.element(dialog.getByRole('heading', { name: 'Invitation created' })).toBeVisible();
		await expect.element(dialog.getByLabelText('Invitation link')).toHaveValue(LINK);
		await expect.element(dialog.getByLabelText('Invitation link')).toHaveFocus();
		await expect
			.element(dialog.getByRole('button', { name: 'Copy Invitation code' }))
			.toBeVisible();
		await expect.element(dialog.getByLabelText('Invitation code')).toHaveValue(CODE);
		await expect.element(dialog.getByText(/Send the link to grace@example.org/)).toBeVisible();
		expect(listWrites(calls)).toEqual([
			{
				method: 'POST',
				path: LIST_PATH,
				csrfToken: CSRF_TOKEN,
				body: { email: 'grace@example.org', expires_at: null, note: null }
			}
		]);

		await userEvent.click(dialog.getByRole('button', { name: 'Done' }));
		await expect.element(page.getByRole('dialog')).not.toBeInTheDocument();
		const values = [...document.querySelectorAll('input')].map((input) => input.value);
		expect(values.join(' ')).not.toContain(CODE);
		expect(document.body.innerHTML).not.toContain(CODE);
	});

	it('creates a transferable invitation without an address', async () => {
		serve({
			[`POST ${LIST_PATH}`]: () =>
				Response.json(
					{
						invitation: createInvitation({ kind: 'transferable', email: null }),
						code: CODE,
						link: LINK
					},
					{ status: 201 }
				)
		});
		await openConsolePage(390, InvitationsOverview, {});
		await userEvent.click(page.getByRole('button', { name: 'Create invitation' }));
		const dialog = page.getByRole('dialog');
		await userEvent.selectOptions(dialog.getByLabelText('Type'), 'transferable');
		await userEvent.fill(dialog.getByLabelText('Note (optional)'), 'For the workshop');
		await userEvent.click(dialog.getByRole('button', { name: 'Create invitation' }));

		await expect.element(dialog.getByText(/Anyone who has the link or the code/)).toBeVisible();
		const body = listWrites(calls).at(0)?.body as Record<string, unknown>;
		expect(body.email).toBeNull();
		expect(body.note).toBe('For the workshop');
		expect(typeof body.expires_at).toBe('string');
		expect(document.documentElement.scrollWidth).toBe(390);
	});

	it('shows a refused address on the field', async () => {
		serve({ [`POST ${LIST_PATH}`]: () => answerError(400, 'invalid_email') });
		await openConsolePage(1280, InvitationsOverview, {});
		await userEvent.click(page.getByRole('button', { name: 'Create invitation' }));
		const dialog = page.getByRole('dialog');
		await userEvent.fill(dialog.getByLabelText('Email address'), 'grace@example');
		await userEvent.click(dialog.getByRole('button', { name: 'Create invitation' }));

		await expect
			.element(dialog.getByLabelText('Email address'))
			.toHaveAccessibleDescription(/Enter a valid email address\./);
	});

	it('revokes an invitation after a confirmation', async () => {
		invitations = [createInvitation({ status: 'pending_verification' })];
		serve({
			[`POST ${LIST_PATH}/${INVITATION_ID}/revoke`]: () => {
				invitations = [createInvitation({ status: 'revoked', revoked_at: '2026-12-21T10:00:00Z' })];
				return Response.json({ invitation: invitations[0] });
			}
		});
		await openConsolePage(1280, InvitationsOverview, {});
		await userEvent.click(page.getByRole('button', { name: 'Revoke' }));
		const dialog = page.getByRole('dialog');

		await expect.element(dialog).toHaveAccessibleDescription(/loses its admission/);
		await expect.element(dialog.getByText('Personal · grace@example.org')).toBeVisible();
		await userEvent.click(dialog.getByRole('button', { name: 'Revoke' }));

		await expect.element(page.getByText('The invitation was revoked.')).toBeVisible();
		await expect
			.element(page.getByRole('heading', { name: 'Invitations', level: 2 }))
			.toHaveFocus();
		await expect.element(page.getByRole('button', { name: 'Revoke' })).not.toBeInTheDocument();
		expect(listWrites(calls)).toMatchObject([
			{ method: 'POST', path: `${LIST_PATH}/${INVITATION_ID}/revoke`, csrfToken: CSRF_TOKEN }
		]);
	});

	it('explains why a used invitation cannot be revoked', async () => {
		invitations = [createInvitation()];
		serve({
			[`POST ${LIST_PATH}/${INVITATION_ID}/revoke`]: () => answerError(409, 'invitation_redeemed')
		});
		await openConsolePage(1280, InvitationsOverview, {});
		await userEvent.click(page.getByRole('button', { name: 'Revoke' }));
		await userEvent.click(page.getByRole('dialog').getByRole('button', { name: 'Revoke' }));

		await expect.element(page.getByText(/already used by a confirmed account/)).toBeVisible();
	});
});
