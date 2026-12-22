// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page as browserPage, userEvent } from 'vitest/browser';
import { replaceState } from '$app/navigation';
import { page } from '$app/state';
import { closePage, openPage, query, signOutTestAccount } from '#lib/testing/page-harness.ts';
import AccessPage from '../../../routes/access/+page.svelte';
import InvitePage from '../../../routes/invite/+page.svelte';
import RegisterPage from '../../../routes/register/+page.svelte';
import type { Admission, InstanceSettings } from './instance.ts';

vi.mock('$app/env/public', () => ({
	RHEMON_TERMS_URL: undefined,
	RHEMON_PRIVACY_URL: undefined,
	RHEMON_LEGAL_NOTICE_URL: undefined,
	RHEMON_SOURCE_CODE_URL: undefined,
	RHEMON_STUDIO_ENABLED: false
}));
vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));
vi.mock('$app/navigation', () => ({
	goto: vi.fn(() => Promise.resolve()),
	invalidateAll: vi.fn(() => Promise.resolve()),
	replaceState: vi.fn(() =>
		history.replaceState(null, '', `${window.location.pathname}${window.location.search}`)
	),
	afterNavigate: (callback: () => void) => queueMicrotask(callback),
	beforeNavigate: () => {},
	onNavigate: () => {}
}));

const PRIVATE: InstanceSettings = { access: 'private', registration: 'invitation_only' };
const CODE = 'RHMN-ABCDE-FGHJK-MNPQR-STVWX';
const RESTRICTED_HEADER = '.site-header.restricted';
const ACCOUNT = {
	id: '0198f2d0-0000-7000-8000-000000000030',
	username: 'ada',
	display_name: 'Ada Lovelace',
	default_avatar_color: 3
};

type Answer = (body: unknown) => Response;

interface ApiCall {
	method: string;
	path: string;
	body: unknown;
}

let calls: ApiCall[] = [];

function failWith(status: number, code: string): Response {
	return Response.json({ error: { code, message: '' } }, { status });
}

function stubApi(answers: Record<string, Answer>) {
	calls = [];
	vi.stubGlobal('fetch', (path: string, init?: RequestInit) => {
		const method = init?.method ?? 'GET';
		const body = typeof init?.body === 'string' ? (JSON.parse(init.body) as unknown) : null;
		calls.push({ method, path, body });
		const answer = answers[`${method} ${path}`];
		return Promise.resolve(answer ? answer(body) : failWith(401, 'unauthenticated'));
	});
}

function layoutFor(admission: Admission, instance: InstanceSettings = PRIVATE) {
	page.data = { instance, admission };
	return { data: { instance, admission }, readySelector: RESTRICTED_HEADER };
}

async function openAccessPage(
	width: number,
	Page: typeof AccessPage,
	admission: Admission,
	instance: InstanceSettings = PRIVATE
) {
	const layout = layoutFor(admission, instance);
	await openPage(width, Page, { params: {}, data: layout.data }, layout);
}

function findCall(method: string, path: string): ApiCall | undefined {
	return calls.find((call) => call.method === method && call.path === path);
}

async function enterCode(code: string) {
	await browserPage.getByRole('textbox', { name: 'Invitation code' }).fill(code);
	await userEvent.keyboard('{Enter}');
}

async function register() {
	await browserPage.getByRole('textbox', { name: 'Username' }).fill('grace');
	await browserPage.getByRole('textbox', { name: 'Email address' }).fill('grace@example.org');
	await browserPage.getByLabelText('Password', { exact: true }).fill('a long enough password');
	await browserPage.getByRole('button', { name: 'Create account' }).click();
}

beforeEach(() => {
	page.data = {};
});

afterEach(async () => {
	await closePage();
	page.data = {};
	history.replaceState(null, '', window.location.pathname);
	vi.unstubAllGlobals();
});

describe('the access page of a private instance', () => {
	it('offers signing in and an invitation code without the encyclopedia around it', async () => {
		stubApi({});
		await openAccessPage(390, AccessPage, 'signed-out');

		await expect
			.element(browserPage.getByRole('heading', { level: 1 }))
			.toHaveTextContent('Welcome to Rhemon');
		await expect
			.element(browserPage.getByRole('textbox', { name: 'Username or email address' }))
			.toBeVisible();
		await expect
			.element(browserPage.getByRole('textbox', { name: 'Invitation code' }))
			.toBeVisible();
		expect(document.querySelector('.site-header search, .site-header .search-link')).toBeNull();
		expect(document.querySelector('.menu-button, .account-links')).toBeNull();
		expect(query('.site-header .preferences').checkVisibility()).toBe(true);
	});

	it('creates an account with a checked invitation code', async () => {
		stubApi({
			'POST /api/v1/invitations/check': () =>
				Response.json({ kind: 'personal', expires_at: '2027-01-31T12:00:00Z' }),
			'POST /api/v1/auth/register': () => new Response(null, { status: 202 })
		});
		await openAccessPage(1280, AccessPage, 'signed-out');

		await enterCode(CODE);
		await expect
			.element(browserPage.getByRole('heading', { level: 1 }))
			.toHaveTextContent('Create account');
		await expect
			.element(browserPage.getByText('Use the email address it was sent to.', { exact: false }))
			.toBeVisible();
		await expect.element(browserPage.getByText('January 31, 2027', { exact: false })).toBeVisible();

		await register();

		await expect
			.element(browserPage.getByRole('heading', { level: 1 }))
			.toHaveTextContent('Check your email');
		expect(findCall('POST', '/api/v1/invitations/check')?.body).toEqual({ code: CODE });
		expect(findCall('POST', '/api/v1/auth/register')?.body).toMatchObject({
			username: 'grace',
			email: 'grace@example.org',
			invitation_code: CODE
		});
	});

	it.each([
		[400, 'invitation_invalid', /This invitation code is not valid\./],
		[409, 'invitation_expired', /This invitation has expired\./],
		[409, 'invitation_revoked', /This invitation has been withdrawn\./],
		[409, 'invitation_redeemed', /This invitation has already been used\./]
	])('explains a code answered with %i %s', async (status, code, message) => {
		stubApi({ 'POST /api/v1/invitations/check': () => failWith(status, code) });
		await openAccessPage(390, AccessPage, 'signed-out');

		await enterCode(CODE);

		const field = browserPage.getByRole('textbox', { name: 'Invitation code' });
		await expect.element(field).toHaveAccessibleDescription(message);
		await expect.element(field).toHaveAttribute('aria-invalid', 'true');
	});

	it('returns to the code when the invitation was used up in the meantime', async () => {
		stubApi({
			'POST /api/v1/invitations/check': () =>
				Response.json({ kind: 'transferable', expires_at: null }),
			'POST /api/v1/auth/register': () => failWith(409, 'invitation_redeemed')
		});
		await openAccessPage(1280, AccessPage, 'signed-out');

		await enterCode(CODE);
		await register();

		await expect
			.element(browserPage.getByRole('textbox', { name: 'Invitation code' }))
			.toHaveAccessibleDescription(/This invitation has already been used\./);
	});

	it('asks for an address that matches a personal invitation', async () => {
		stubApi({
			'POST /api/v1/invitations/check': () => Response.json({ kind: 'personal', expires_at: null }),
			'POST /api/v1/auth/register': () => failWith(409, 'invitation_email_mismatch')
		});
		await openAccessPage(1280, AccessPage, 'signed-out');

		await enterCode(CODE);
		await register();

		await expect
			.element(browserPage.getByRole('textbox', { name: 'Email address' }))
			.toHaveAccessibleDescription(/Use the email address this invitation was sent to\./);
	});

	it('shows accounts that wait for access what they can still do', async () => {
		stubApi({ 'GET /api/v1/account': () => Response.json({ account: ACCOUNT }) });
		await openAccessPage(390, AccessPage, 'waiting');

		await expect
			.element(browserPage.getByRole('heading', { level: 1 }))
			.toHaveTextContent('Your account is waiting for access');
		await expect.element(browserPage.getByText('You are signed in as Ada Lovelace.')).toBeVisible();
		await expect
			.element(browserPage.getByRole('link', { name: 'Sessions' }))
			.toHaveAttribute('href', '/settings/sessions');
		await expect.element(browserPage.getByRole('button', { name: 'Sign out' })).toBeVisible();
		expect(calls.some(({ path }) => path.startsWith('/api/v1/notifications'))).toBe(false);
	});

	it('offers another try when the access could not be checked', async () => {
		stubApi({});
		await openAccessPage(390, AccessPage, 'unavailable');

		await expect.element(browserPage.getByText('Your access could not be checked')).toBeVisible();
		await expect.element(browserPage.getByRole('button', { name: 'Try again' })).toBeVisible();
	});

	it('only offers signing in while registration is closed', async () => {
		stubApi({});
		await openAccessPage(390, AccessPage, 'signed-out', {
			access: 'private',
			registration: 'closed'
		});

		await expect
			.element(browserPage.getByRole('textbox', { name: 'Username or email address' }))
			.toBeVisible();
		expect(document.querySelector('input[name="invitation_code"]')).toBeNull();
	});
});

describe('invitation links', () => {
	it('check the code from the link and remove it from the address', async () => {
		stubApi({
			'POST /api/v1/invitations/check': () =>
				Response.json({ kind: 'transferable', expires_at: null })
		});
		history.replaceState(null, '', `${window.location.pathname}#code=${CODE}`);
		await openAccessPage(390, InvitePage, 'signed-out');

		await expect
			.element(browserPage.getByRole('heading', { level: 1 }))
			.toHaveTextContent('Create account');
		expect(findCall('POST', '/api/v1/invitations/check')?.body).toEqual({ code: CODE });
		expect(window.location.hash).toBe('');
		expect(vi.mocked(replaceState)).toHaveBeenCalled();
		expect(document.head.querySelector('meta[name="referrer"]')?.getAttribute('content')).toBe(
			'no-referrer'
		);
	});

	it('checks a link opened while the page is already open', async () => {
		const other = 'RHMN-ZYXWV-TSRQP-NMKJH-GFEDC';
		stubApi({
			'POST /api/v1/invitations/check': () =>
				Response.json({ kind: 'transferable', expires_at: null })
		});
		await openAccessPage(390, InvitePage, 'signed-out');
		await expect
			.element(browserPage.getByRole('heading', { level: 1 }))
			.toHaveTextContent('Enter your invitation code');

		window.location.hash = `code=${other}`;

		await expect
			.element(browserPage.getByRole('heading', { level: 1 }))
			.toHaveTextContent('Create account');
		expect(findCall('POST', '/api/v1/invitations/check')?.body).toEqual({ code: other });
		expect(window.location.hash).toBe('');
	});

	it('ask for the code when the link has none', async () => {
		stubApi({});
		await openAccessPage(390, InvitePage, 'signed-out');

		await expect
			.element(browserPage.getByRole('heading', { level: 1 }))
			.toHaveTextContent('Enter your invitation code');
		expect(findCall('POST', '/api/v1/invitations/check')).toBeUndefined();
	});
});

describe('registration', () => {
	it('asks for an invitation code first on an instance that requires one', async () => {
		stubApi({});
		const instance: InstanceSettings = { access: 'public', registration: 'invitation_only' };
		page.data = { instance, admission: null };
		await openPage(
			390,
			RegisterPage,
			{},
			{
				data: { instance, admission: null },
				readySelector: '.account-links:not(.pending) .sign-in'
			}
		);

		await expect
			.element(browserPage.getByRole('textbox', { name: 'Invitation code' }))
			.toBeVisible();
		expect(document.querySelector('input[name="username"]')).toBeNull();
	});

	it('explains that registration is closed', async () => {
		stubApi({});
		const instance: InstanceSettings = { access: 'public', registration: 'closed' };
		page.data = { instance, admission: null };
		await openPage(
			390,
			RegisterPage,
			{},
			{
				data: { instance, admission: null },
				readySelector: '.account-links:not(.pending) .sign-in'
			}
		);

		await expect
			.element(browserPage.getByRole('heading', { level: 1 }))
			.toHaveTextContent('Registration is closed');
		expect(document.querySelector('input[name="username"]')).toBeNull();
	});

	it('stays as it is on an open instance', async () => {
		signOutTestAccount();
		stubApi({});
		await openPage(390, RegisterPage, {});

		await expect.element(browserPage.getByRole('textbox', { name: 'Username' })).toBeVisible();
		expect(document.querySelector('input[name="invitation_code"]')).toBeNull();
	});
});
