// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import { closePage, openPage, query } from '#lib/testing/page-harness.ts';
import { page as pageState } from '#lib/testing/page-state.ts';
import { ACCOUNT_ID, refuse, serveConsoleApi } from '../console-api.fixture.ts';
import { createArticleResult, FIRST_ID, HEAD_ID, MIDDLE_ID } from './redaction-api.fixture.ts';
import ListPage from './redaction-list.fixture.svelte';

const WIDTH = 1280;

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

const stored = {
	id: FIRST_ID,
	actor_id: ACCOUNT_ID,
	category: 'privacy',
	case_reference: 'CASE-7',
	subject: { type: 'article', id: HEAD_ID },
	targets: { elements: [MIDDLE_ID], revisions: 'all' },
	affected: createArticleResult(FIRST_ID).affected,
	replay_of: null,
	created_at: '2026-12-20T10:00:00Z',
	register: 'written'
};

function serveList(permissions: string[], redactions: unknown[], next: string | null = null) {
	return serveConsoleApi(permissions, {
		'/api/v1/redactions': () => Response.json({ redactions, next_before: next })
	});
}

beforeEach(() => {
	pageState.route.id = '/console/redactions';
	pageState.url = new URL('https://rhemon.example/console/redactions');
});

afterEach(closePage);

describe('the list of permanent removals', () => {
	it.each([WIDTH, 320])('explains counts and the register at %i pixels', async (width) => {
		const pending = { ...stored, id: MIDDLE_ID, case_reference: 'CASE-8', register: 'pending' };
		serveList(['content.redact'], [stored, pending], FIRST_ID);
		await openPage(width, ListPage, {});
		await expect.element(page.getByRole('heading', { name: 'CASE-7' })).toBeVisible();
		await expect
			.element(page.getByText(/2 versions cleaned · 1 version with new/).first())
			.toBeVisible();
		await userEvent.click(page.getByText(/Show details/).nth(1));
		await expect.element(page.getByText(/adds the entry to the register auto/)).toBeVisible();
		await expect.element(page.getByText('You', { exact: true }).last()).toBeVisible();
		expect(document.documentElement.scrollWidth).toBe(width);
		expect(query('a[href*="before="]').getAttribute('href')).toBe(
			`/console/redactions?before=${FIRST_ID}`
		);
	});

	it('offers a new removal only with the permission', async () => {
		serveList(['audit_log.read'], []);
		await openPage(WIDTH, ListPage, {});
		await expect.element(page.getByText(/Nothing has been removed permanently/)).toBeVisible();
		expect(document.querySelector('a[href="/console/redactions/new"]')).toBeNull();
	});

	it('offers a retry after a failure', async () => {
		let failing = true;
		serveConsoleApi(['content.redact'], {
			'/api/v1/redactions': () =>
				failing
					? refuse(500, 'internal_error')
					: Response.json({ redactions: [stored], next_before: null })
		});
		await openPage(WIDTH, ListPage, {});
		await expect.element(page.getByText('The removals could not be loaded')).toBeVisible();
		failing = false;
		await userEvent.click(page.getByRole('button', { name: 'Try again' }));
		await expect.element(page.getByRole('heading', { name: 'CASE-7' })).toBeVisible();
		expect(query('a[href="/console/redactions/new"]').textContent).toContain('Remove content');
	});
});
