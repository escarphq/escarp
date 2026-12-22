// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import { invalidateAll } from '$app/navigation';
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
import AccessSettingsPanel from './AccessSettingsPanel.svelte';

const SETTINGS_PATH = '/api/v1/instance/settings';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));
vi.mock('$app/navigation', () => ({
	goto: vi.fn(() => Promise.resolve()),
	invalidateAll: vi.fn(() => Promise.resolve()),
	afterNavigate: () => {},
	beforeNavigate: () => {},
	onNavigate: () => {}
}));

let calls: ApiCall[];

function describeSettings(changes: Record<string, unknown> = {}) {
	return {
		settings: {
			access: 'public',
			registration: 'open',
			updated_at: '2026-12-20T10:00:00Z',
			updated_by: { id: OWN_ACCOUNT_ID, username: 'ada' },
			...changes
		}
	};
}

function serve(save: ApiAnswer): void {
	calls = installFakeApi({
		'GET /api/v1/account/permissions': answerPermissions(['instance.configure']),
		[`GET ${SETTINGS_PATH}`]: () => Response.json(describeSettings()),
		[`PATCH ${SETTINGS_PATH}`]: save
	});
}

afterEach(async () => {
	vi.mocked(invalidateAll).mockClear();
	await closePage();
});

describe('access settings', () => {
	it('makes Rhemon private after showing what changes', async () => {
		serve(() =>
			Response.json(describeSettings({ access: 'private', registration: 'invitation_only' }))
		);
		await openConsolePage(1280, AccessSettingsPanel, {});
		await expect.element(page.getByRole('button', { name: 'Review change' })).toBeDisabled();

		await userEvent.click(page.getByRole('radio', { name: /^Private/ }));
		await userEvent.click(page.getByRole('radio', { name: /^With invitation/ }));
		await userEvent.click(page.getByRole('button', { name: 'Review change' }));
		const dialog = page.getByRole('dialog', { name: 'Make Rhemon private' });

		await expect.element(dialog.getByText(/lose access with their next request/)).toBeVisible();
		await expect.element(dialog.getByText(/need an invitation code/)).toBeVisible();
		expect(listWrites(calls)).toEqual([]);
		await userEvent.click(dialog.getByRole('button', { name: 'Make Rhemon private' }));

		await expect.element(page.getByText('The access settings were changed.')).toBeVisible();
		expect(listWrites(calls)).toEqual([
			{
				method: 'PATCH',
				path: SETTINGS_PATH,
				csrfToken: CSRF_TOKEN,
				body: { access: 'private', registration: 'invitation_only' }
			}
		]);
		expect(invalidateAll).toHaveBeenCalled();
		await expect.element(page.getByRole('button', { name: 'Review change' })).toBeDisabled();
	});

	it('sends only the registration when access stays', async () => {
		serve(() => Response.json(describeSettings({ registration: 'closed' })));
		await openConsolePage(390, AccessSettingsPanel, {});
		await userEvent.click(page.getByRole('radio', { name: /^Closed/ }));
		await userEvent.click(page.getByRole('button', { name: 'Review change' }));
		const dialog = page.getByRole('dialog', { name: 'Change registration' });
		await expect.element(dialog.getByText(/not even with an invitation code/)).toBeVisible();
		await userEvent.click(dialog.getByRole('button', { name: 'Change registration' }));

		await expect.element(page.getByText('The access settings were changed.')).toBeVisible();
		expect(listWrites(calls).at(0)?.body).toEqual({ registration: 'closed' });
		expect(document.documentElement.scrollWidth).toBe(390);
	});

	it('keeps the dialog open and explains a refusal', async () => {
		serve(() => answerError(409, 'own_admission_missing'));
		await openConsolePage(1280, AccessSettingsPanel, {});
		await userEvent.click(page.getByRole('radio', { name: /^Private/ }));
		await userEvent.click(page.getByRole('button', { name: 'Review change' }));
		const dialog = page.getByRole('dialog');
		await userEvent.click(dialog.getByRole('button', { name: 'Make Rhemon private' }));

		await expect.element(dialog.getByText(/your own account is not admitted/i)).toBeVisible();
		expect(invalidateAll).not.toHaveBeenCalled();
	});

	it('discards unsaved changes', async () => {
		serve(() => Response.json(describeSettings()));
		await openConsolePage(1280, AccessSettingsPanel, {});
		await userEvent.click(page.getByRole('radio', { name: /^Private/ }));
		await userEvent.click(page.getByRole('button', { name: 'Discard changes' }));

		await expect.element(page.getByRole('radio', { name: /^Public/ })).toBeChecked();
		await expect.element(page.getByRole('button', { name: 'Review change' })).toBeDisabled();
	});
});
