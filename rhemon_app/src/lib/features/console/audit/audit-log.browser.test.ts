// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import { goto } from '$app/navigation';
import { closePage, openPage, query } from '#lib/testing/page-harness.ts';
import { page as pageState } from '#lib/testing/page-state.ts';
import { ACCOUNT_ID, refuse, serveConsoleApi, type ApiCall } from '../console-api.fixture.ts';
import AuditPage from './audit-log.fixture.svelte';

const WIDTH = 1280;
const ROLE_ID = '0198f2d0-0000-7000-8000-000000000040';
const OLDEST_ID = '0198f2d0-0000-7000-8000-000000000050';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));
vi.mock('$app/navigation', () => ({
	goto: vi.fn(() => Promise.resolve()),
	invalidateAll: vi.fn(() => Promise.resolve()),
	afterNavigate: () => {},
	beforeNavigate: () => {},
	onNavigate: () => {}
}));

const entries = [
	{
		id: '0198f2d0-0000-7000-8000-000000000052',
		occurred_at: '2026-12-20T10:00:00Z',
		action: 'role.deleted',
		actor: { id: ACCOUNT_ID, username: 'ada' },
		target: { type: 'role', id: ROLE_ID, username: null },
		details: { name: 'Night watch', note: '<img src=x>' }
	},
	{
		id: '0198f2d0-0000-7000-8000-000000000051',
		occurred_at: '2026-12-19T10:00:00Z',
		action: 'administrator.granted',
		actor: null,
		target: { type: 'identity', id: ACCOUNT_ID, username: 'ada' },
		details: { source: 'command_line' }
	},
	{
		id: OLDEST_ID,
		occurred_at: '2026-12-18T10:00:00Z',
		action: 'badge.awarded',
		actor: { id: ROLE_ID, username: null },
		target: { type: 'identity', id: ACCOUNT_ID, username: null },
		details: {}
	}
];

function serveEntries(served: unknown[] = entries, next: string | null = null): ApiCall[] {
	return serveConsoleApi(['audit_log.read'], {
		'/api/v1/audit-log': () => Response.json({ entries: served, next_before: next })
	});
}

function readRequest(calls: readonly ApiCall[]): Record<string, string> {
	const call = calls.find(({ path }) => path.startsWith('/api/v1/audit-log'));
	return Object.fromEntries(new URL(call?.path ?? '', 'https://rhemon.example').searchParams);
}

function openAddress(search: string) {
	pageState.url = new URL(`https://rhemon.example/console/audit-log${search}`);
}

beforeEach(() => {
	pageState.route.id = '/console/audit-log';
	openAddress('');
});

afterEach(async () => {
	await closePage();
	vi.mocked(goto).mockClear();
});

describe('the audit log', () => {
	it.each([WIDTH, 320])('shows who did what at %i pixels', async (width) => {
		const calls = serveEntries(entries, OLDEST_ID);
		await openPage(width, AuditPage, {});
		await expect.element(page.getByText('Night watch')).toBeVisible();
		expect(readRequest(calls)).toEqual({ limit: '50' });
		const table = query('table').textContent;
		expect(table).toContain('Granted administrator rights');
		expect(table).toContain('badge.awarded');
		expect(table).toContain('Deleted account');
		await userEvent.click(page.getByRole('button', { name: /Details Deleted a role/ }));
		await expect.element(page.getByText('<img src=x>')).toBeVisible();
		expect(document.querySelector('table img')).toBeNull();
		expect(document.documentElement.scrollWidth).toBe(width);
		expect(query('a[href*="before="]').getAttribute('href')).toBe(
			`/console/audit-log?before=${OLDEST_ID}`
		);
	});

	it('puts the filter into the page address', async () => {
		serveEntries();
		await openPage(WIDTH, AuditPage, {});
		await userEvent.selectOptions(page.getByLabelText('Action'), 'role.*');
		await userEvent.fill(page.getByLabelText('Username of the person'), '@Ada');
		await userEvent.fill(page.getByLabelText('From'), '2026-12-02');
		await userEvent.fill(page.getByLabelText('Until and including'), '2026-12-01');
		await userEvent.click(page.getByRole('button', { name: 'Apply filter' }));
		await expect.element(page.getByText(/not before the first day/)).toBeVisible();
		expect(goto).not.toHaveBeenCalled();
		await userEvent.fill(page.getByLabelText('Until and including'), '2026-12-20');
		await userEvent.click(page.getByRole('button', { name: 'Apply filter' }));
		await vi.waitFor(() => expect(goto).toHaveBeenCalled());
		expect(vi.mocked(goto).mock.calls[0][0]).toBe(
			'/console/audit-log?action=role.*&actor=ada&from=2026-12-02&until=2026-12-20'
		);
	});

	it('restores the filter from the address and leaves the filtering to the server', async () => {
		openAddress('?action=comment.*&actor=ada&target_type=comment');
		const calls = serveEntries();
		await openPage(WIDTH, AuditPage, {});
		await expect.element(page.getByText('Night watch')).toBeVisible();
		expect(readRequest(calls)).toEqual({
			limit: '50',
			action: 'comment.*',
			actor: 'ada',
			target_type: 'comment'
		});
		expect(query('table').textContent).toContain('badge.awarded');
		expect(query('main').textContent).not.toContain('covers only this page');
		await expect.element(page.getByLabelText('Username of the person')).toHaveValue('ada');
		await expect.element(page.getByLabelText('Action')).toHaveValue('comment.*');
		await expect.element(page.getByLabelText('Concerns')).toHaveValue('comment');
		await expect.element(page.getByRole('link', { name: 'Clear filter' })).toBeVisible();
	});

	it('names the new actions and formats the end of a restriction', async () => {
		serveEntries([
			{
				id: '0198f2d0-0000-7000-8000-000000000053',
				occurred_at: '2026-12-21T10:00:00Z',
				action: 'account.restricted',
				actor: { id: ACCOUNT_ID, username: 'ada' },
				target: { type: 'identity', id: ACCOUNT_ID, username: 'mallory' },
				details: { restriction_id: ROLE_ID, expires_at: null }
			},
			{
				id: '0198f2d0-0000-7000-8000-000000000054',
				occurred_at: '2026-12-21T11:00:00Z',
				action: 'comment.removed',
				actor: { id: ACCOUNT_ID, username: 'ada' },
				target: { type: 'comment', id: ROLE_ID, username: null },
				details: { article_id: OLDEST_ID, author_id: ACCOUNT_ID, erased: true }
			}
		]);
		await openPage(WIDTH, AuditPage, {});
		await expect.element(page.getByRole('table')).toBeVisible();
		expect(query('table').textContent).toContain('Restricted an account');
		expect(query('table').textContent).toContain('Removed a comment');
		expect(query('table').textContent).toContain('Comment');
		await userEvent.click(page.getByRole('button', { name: /Details Restricted an account/ }));
		await expect.element(page.getByText('No end')).toBeVisible();
		await userEvent.click(page.getByRole('button', { name: /Details Removed a comment/ }));
		await expect.element(page.getByText('Text erased completely')).toBeVisible();
		expect(document.documentElement.scrollWidth).toBe(WIDTH);
	});

	it('explains a filter the server rejected', async () => {
		openAddress('?action=nonsense');
		serveConsoleApi(['audit_log.read'], {
			'/api/v1/audit-log': () => refuse(400, 'invalid_query')
		});
		await openPage(WIDTH, AuditPage, {});
		await expect
			.element(page.getByText(/did not accept this filter\. Check the action/))
			.toBeVisible();
		await expect.element(page.getByRole('link', { name: 'Clear filter' })).toBeVisible();
	});

	it('explains an empty log and an invalid address', async () => {
		serveEntries([]);
		await openPage(WIDTH, AuditPage, {});
		await expect.element(page.getByText('Nothing has been recorded yet.')).toBeVisible();
		await closePage();
		openAddress('?before=nonsense');
		serveConsoleApi(['audit_log.read'], {
			'/api/v1/audit-log': () => refuse(400, 'invalid_query')
		});
		await openPage(WIDTH, AuditPage, {});
		await expect.element(page.getByText(/did not accept this filter or page/)).toBeVisible();
	});
});
