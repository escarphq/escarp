// SPDX-License-Identifier: AGPL-3.0-only

import type { Component } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import PasswordSettings from '#lib/features/account-settings/PasswordSettings.svelte';
import PreferenceSettings from '#lib/features/account-settings/PreferenceSettings.svelte';
import { closePage, openPage, query, signOutTestAccount } from '#lib/testing/page-harness.ts';
import ForgotPasswordPage from '../../../routes/forgot-password/+page.svelte';
import LoginPage from '../../../routes/login/+page.svelte';
import RegisterPage from '../../../routes/register/+page.svelte';
import ResetPasswordPage from '../../../routes/reset-password/+page.svelte';
import ResendPage from '../../../routes/verify-email/resend/+page.svelte';

const WIDTHS = [320, 390];
const RESET_TOKEN = 'a'.repeat(64);
const FORMS: [string, Component<Record<string, never>>][] = [
	['sign in', LoginPage],
	['registration', RegisterPage],
	['forgotten password', ForgotPasswordPage],
	['new password', ResetPasswordPage],
	['confirmation email', ResendPage],
	['password settings', PasswordSettings],
	['preferences', PreferenceSettings]
];

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

beforeEach(() => {
	signOutTestAccount();
	document.documentElement.style.fontSize = '200%';
	window.location.hash = `token=${RESET_TOKEN}`;
});

afterEach(async () => {
	await closePage();
	document.documentElement.style.fontSize = '';
	history.replaceState(null, '', window.location.pathname + window.location.search);
});

describe.each(WIDTHS)('account forms at %i px with a doubled font size', (width) => {
	it.each(FORMS)('fit into the page: %s', async (_, Page) => {
		await openPage(width, Page, {});

		const controls = Array.from(query('main').querySelectorAll('input'));
		expect(controls.length).toBeGreaterThan(0);
		for (const control of controls) {
			const { left, right } = control.getBoundingClientRect();
			expect(left).toBeGreaterThanOrEqual(0);
			expect(right).toBeLessThanOrEqual(width);
		}
		expect(document.documentElement.scrollWidth).toBe(width);
	});
});
