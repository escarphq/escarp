// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import { page as appPage } from '$app/state';
import { closePage } from '#lib/testing/page-harness.ts';
import { openConsolePage } from '../testing/console-page.ts';
import {
	answerError,
	answerPermissions,
	installFakeApi,
	type ApiAnswer,
	type ApiCall
} from '../testing/fake-api.ts';
import SystemOverview from './SystemOverview.svelte';

const STATUS_PATH = '/api/v1/instance/status';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

let calls: ApiCall[];
const initialRoute = appPage.route;

const STATUS = {
	checked_at: '2026-12-22T10:00:00Z',
	database: { state: 'ok' },
	search: { state: 'delayed', lag_seconds: 900 },
	register: { state: 'rebuilding' },
	queues: [
		{ name: 'email_verification', pending: null, oldest_age_seconds: null, state: 'disabled' },
		{ name: 'media_processing', pending: 3, oldest_age_seconds: 42, state: 'ok' },
		{ name: 'media_deletion', pending: 0, oldest_age_seconds: null, state: 'failing' },
		{ name: 'archive_export', pending: 7, oldest_age_seconds: 1, state: 'ok' }
	]
};

function serve(permissions: string[], answer: ApiAnswer = () => Response.json(STATUS)): void {
	calls = installFakeApi({
		'GET /api/v1/account/permissions': answerPermissions(permissions),
		[`GET ${STATUS_PATH}`]: answer
	});
}

beforeEach(() => {
	appPage.route = { id: '/console/system' };
});

afterEach(async () => {
	appPage.route = initialRoute;
	await closePage();
});

describe('the system status', () => {
	it('is only offered with the permission to view the system', async () => {
		serve(['accounts.admit']);
		await openConsolePage(1280, SystemOverview, {});

		await expect.element(page.getByText('No access')).toBeVisible();
		expect(document.querySelector('nav')?.textContent).not.toContain('System');
		expect(calls.some(({ path }) => path === STATUS_PATH)).toBe(false);
	});

	it('shows the services and queues and hides the counts of email queues', async () => {
		serve(['system.view']);
		await openConsolePage(320, SystemOverview, {});
		const table = page.getByRole('table', { name: 'Background queues' });

		await expect.element(page.getByText('Longest waiting change: 15 minutes')).toBeVisible();
		await expect.element(page.getByText('Unknown state')).toBeVisible();
		await expect
			.element(table.getByRole('row', { name: /Media processing 3 42 seconds Working/ }))
			.toBeVisible();
		await expect
			.element(table.getByRole('row', { name: /Confirmation emails .*Not reported.*Not set up/ }))
			.toBeVisible();
		await expect.element(table.getByText('Failing')).toBeVisible();
		expect(table.getByText('archive_export').elements()).toEqual([]);
		await expect.element(page.getByText(/Email queues only report their state/)).toBeVisible();
		expect(document.documentElement.scrollWidth).toBe(320);
	});

	it('can be checked again after a failure', async () => {
		let failing = true;
		serve(['system.view'], () =>
			failing ? answerError(500, 'internal_error') : Response.json(STATUS)
		);
		await openConsolePage(1280, SystemOverview, {});
		await expect.element(page.getByText('The system status could not be loaded')).toBeVisible();

		failing = false;
		await userEvent.click(page.getByRole('button', { name: 'Try again' }));
		await expect.element(page.getByText('Database')).toBeVisible();
	});
});
