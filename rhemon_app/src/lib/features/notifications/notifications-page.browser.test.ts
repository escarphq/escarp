// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import { page as currentPage } from '$app/state';
import {
	answerError,
	CSRF_TOKEN,
	installFakeApi,
	listWrites,
	type ApiAnswer
} from '#lib/features/console/testing/fake-api.ts';
import { ARTICLE_JSON, REVISION_ID } from '#lib/testing/changes.ts';
import {
	CHANGE_NOTIFICATION,
	COMMENT_ID,
	COMMENT_NOTIFICATION,
	REPLY_NOTIFICATION
} from '#lib/testing/notifications.ts';
import {
	closePage,
	openPage,
	query,
	signInTestAccount,
	signOutTestAccount
} from '#lib/testing/page-harness.ts';
import NotificationsPage from '../../../routes/notifications/+page.svelte';

const LIST_PATH = '/api/v1/account/notifications';
const COUNT_PATH = `${LIST_PATH}/unread-count`;
const READ_PATH = `${LIST_PATH}/read`;
const ARTICLE_PAGE_URL = currentPage.url;
const LONG_WORD = 'Pneumonoultramicroscopicsilicovolcanoconiosis'.repeat(2);
const NOTIFICATIONS = [CHANGE_NOTIFICATION, REPLY_NOTIFICATION, COMMENT_NOTIFICATION];

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

function serve(notifications: unknown[], nextCursor: string | null = null): ApiAnswer {
	return () => Response.json({ notifications, next_cursor: nextCursor });
}

function serveCount(unread: number, capped = false): ApiAnswer {
	return () => Response.json({ unread, capped });
}

async function openNotifications(answers: Record<string, ApiAnswer>, width = 1280) {
	const calls = installFakeApi(answers);
	await openPage(width, NotificationsPage, {});
	return calls;
}

async function findEntries(count: number): Promise<HTMLElement[]> {
	return vi.waitFor(() => {
		const entries = [...document.querySelectorAll<HTMLElement>('main .cursor-list li')];
		expect(entries).toHaveLength(count);
		return entries;
	});
}

function describeEntry(entry: HTMLElement): string {
	return (entry.querySelector('.sentence')?.textContent ?? '').replace(/\s+/g, ' ').trim();
}

beforeEach(() => {
	signInTestAccount();
	currentPage.url = new URL('https://rhemon.example/notifications');
});

afterEach(async () => {
	await closePage();
	currentPage.url = ARTICLE_PAGE_URL;
});

describe('the notifications', () => {
	it('say in sentences what happened and link to it', async () => {
		const other = { ...CHANGE_NOTIFICATION, id: 'n-other', kind: 'article_protected' };
		await openNotifications({ [`GET ${LIST_PATH}`]: serve([...NOTIFICATIONS, other]) });
		const entries = await findEntries(4);
		const listLinks = (entry: HTMLElement) =>
			[...entry.querySelectorAll('a')].map((link) => link.getAttribute('href'));

		expect(entries.map(describeEntry)).toEqual([
			'grace changed Granite (English).',
			'grace replied to your comment on Granite (English).',
			'grace commented on Granite (English).',
			'There is news about Granite (English).'
		]);
		expect(listLinks(entries[0])).toEqual([
			'/@grace',
			'/articles/en/granite',
			`/articles/en/granite/compare?to=${REVISION_ID}`
		]);
		expect(listLinks(entries[1])).toEqual([
			'/@grace',
			'/articles/en/granite',
			`/articles/en/granite/discussion#comment-${COMMENT_ID}`
		]);
		expect(listLinks(entries[3])).toEqual(['/articles/en/granite']);
		expect(entries[0].textContent).toContain('Add the melting point');
		expect(entries[1].textContent).toContain('Which source? Page 12');
	});

	it('name unread entries and stay unread when the page is opened', async () => {
		const calls = await openNotifications({ [`GET ${LIST_PATH}`]: serve(NOTIFICATIONS) });
		const entries = await findEntries(3);

		expect(entries.map((entry) => entry.querySelector('.mark')?.textContent)).toEqual([
			'Unread',
			'Unread',
			undefined
		]);
		expect(listWrites(calls)).toEqual([]);
	});

	it('are marked as read up to the newest seen entry, which updates the count', async () => {
		let unread = 2;
		const calls = await openNotifications({
			[`GET ${LIST_PATH}`]: serve(NOTIFICATIONS),
			[`GET ${COUNT_PATH}`]: () => Response.json({ unread, capped: false }),
			[`POST ${READ_PATH}`]: () => {
				unread = 0;
				return new Response(null, { status: 204 });
			}
		});
		await findEntries(3);
		await vi.waitFor(() => expect(document.querySelector('.unread-indicator')).not.toBeNull());

		await userEvent.click(page.getByRole('button', { name: 'Mark all as read' }));

		await vi.waitFor(() =>
			expect(document.activeElement?.textContent).toBe('The notifications are marked as read.')
		);
		expect(document.querySelector('main .mark')).toBeNull();
		await vi.waitFor(() => expect(document.querySelector('.unread-indicator')).toBeNull());
		expect(listWrites(calls)).toEqual([
			{
				method: 'POST',
				path: READ_PATH,
				csrfToken: CSRF_TOKEN,
				body: { until: CHANGE_NOTIFICATION.id }
			}
		]);
	});

	it('stay unread when marking fails', async () => {
		await openNotifications({
			[`GET ${LIST_PATH}`]: serve(NOTIFICATIONS),
			[`POST ${READ_PATH}`]: () => answerError(503, 'service_busy')
		});
		await userEvent.click(page.getByRole('button', { name: 'Mark all as read' }));

		await expect
			.element(page.getByRole('alert').getByText(/The notifications were not marked as read/))
			.toBeVisible();
		expect(document.querySelectorAll('main .mark')).toHaveLength(2);
	});

	it('are loaded again when the newest one no longer exists', async () => {
		let notifications = NOTIFICATIONS;
		await openNotifications({
			[`GET ${LIST_PATH}`]: () => Response.json({ notifications, next_cursor: null }),
			[`POST ${READ_PATH}`]: () => {
				notifications = NOTIFICATIONS.slice(1);
				return answerError(404, 'not_found');
			}
		});
		await findEntries(3);
		await userEvent.click(page.getByRole('button', { name: 'Mark all as read' }));

		await findEntries(2);
		await expect
			.element(page.getByRole('alert').getByText(/the list was loaded again/))
			.toBeVisible();
	});

	it('can be limited to unread ones and are empty after marking them', async () => {
		currentPage.url = new URL('https://rhemon.example/notifications?unread=true');
		let notifications = NOTIFICATIONS.slice(0, 2);
		const calls = await openNotifications({
			[`GET ${LIST_PATH}`]: () => Response.json({ notifications, next_cursor: null }),
			[`POST ${READ_PATH}`]: () => {
				notifications = [];
				return new Response(null, { status: 204 });
			}
		});
		await findEntries(2);
		const filter = query('nav[aria-label="Filter the notifications"]');
		expect(filter.querySelector('[aria-current="page"]')?.textContent.trim()).toBe('Unread');
		expect(filter.querySelector('a:not([aria-current])')?.getAttribute('href')).toBe(
			'/notifications'
		);
		expect(calls.map(({ path }) => path)).toContain(`${LIST_PATH}?limit=25&unread=true`);

		await userEvent.click(page.getByRole('button', { name: 'Mark all as read' }));

		await expect.element(page.getByText('You have no unread notifications.')).toBeVisible();
		await vi.waitFor(() =>
			expect(document.activeElement?.textContent).toBe('The notifications are marked as read.')
		);
	});

	it('load older entries with the cursor', async () => {
		await openNotifications({
			[`GET ${LIST_PATH}`]: ({ path }) =>
				path.includes('cursor=older')
					? Response.json({ notifications: [COMMENT_NOTIFICATION], next_cursor: null })
					: Response.json({ notifications: [CHANGE_NOTIFICATION], next_cursor: 'older' })
		});
		await findEntries(1);
		await userEvent.click(page.getByRole('button', { name: 'Show more' }));

		expect((await findEntries(2)).map(describeEntry)[1]).toBe(
			'grace commented on Granite (English).'
		);
	});

	it('explain the empty page and offer a retry after a failure', async () => {
		let failing = true;
		await openNotifications({
			[`GET ${LIST_PATH}`]: (call) =>
				failing ? answerError(500, 'internal_error') : serve([])(call)
		});
		await expect.element(page.getByText('Your notifications could not be loaded')).toBeVisible();

		failing = false;
		await userEvent.click(page.getByRole('button', { name: 'Try again' }));
		await expect.element(page.getByText('You have no notifications yet.')).toBeVisible();
		expect(query('main .muted a').getAttribute('href')).toBe('/watchlist');
		expect(page.getByRole('button', { name: 'Mark all as read' }).elements()).toEqual([]);
	});

	it('are only offered after signing in, without a private request', async () => {
		signOutTestAccount();
		const calls = await openNotifications({
			'GET /api/v1/account': () => answerError(401, 'unauthenticated')
		});

		await expect.element(page.getByText('Sign in to see your notifications')).toBeVisible();
		expect(query('main a').getAttribute('href')).toBe('/login?return=%2Fnotifications');
		expect(query('meta[name="robots"]').getAttribute('content')).toBe('noindex');
		expect(calls.map(({ path }) => path)).toEqual(['/api/v1/account']);
	});

	it('fit into 320 px', async () => {
		const article = { ...ARTICLE_JSON, title: LONG_WORD };
		const revision = { ...CHANGE_NOTIFICATION.revision, summary: LONG_WORD };
		await openNotifications(
			{ [`GET ${LIST_PATH}`]: serve([{ ...CHANGE_NOTIFICATION, article, revision }]) },
			320
		);
		await findEntries(1);

		expect(document.documentElement.scrollWidth).toBe(320);
	});
});

describe('the unread count', () => {
	const EMPTY = { [`GET ${LIST_PATH}`]: serve([]) };

	it('is named at the account button and next to the menu entry', async () => {
		const calls = await openNotifications({
			...EMPTY,
			[`GET ${COUNT_PATH}`]: serveCount(99, true)
		});
		const trigger = page.getByRole('button', {
			name: 'Account menu for ada. Unread notifications: 99+'
		});
		await userEvent.click(trigger);

		await expect
			.element(page.getByRole('menuitem', { name: 'Notifications 99+ unread' }))
			.toHaveAttribute('href', '/notifications');
		await expect
			.element(page.getByRole('menuitem', { name: 'Watchlist' }))
			.toHaveAttribute('href', '/watchlist');
		expect(calls.filter(({ path }) => path === COUNT_PATH)).toHaveLength(1);
	});

	it('does not change the size of the account button', async () => {
		await openNotifications({ ...EMPTY, [`GET ${COUNT_PATH}`]: serveCount(0) });
		const idle = query('.account-menu .trigger').getBoundingClientRect();
		await closePage();
		await openNotifications({ ...EMPTY, [`GET ${COUNT_PATH}`]: serveCount(5) });
		await vi.waitFor(() => query('.unread-indicator'));

		expect(query('.account-menu .trigger').getBoundingClientRect()).toEqual(idle);
	});

	it('is shown in the mobile menu', async () => {
		await openNotifications({ ...EMPTY, [`GET ${COUNT_PATH}`]: serveCount(4) }, 320);
		await userEvent.click(page.getByRole('button', { name: 'Open menu' }));

		await expect
			.element(page.getByRole('dialog').getByRole('link', { name: 'Notifications 4 unread' }))
			.toBeVisible();
	});

	it('and both menu entries are hidden without the endpoint', async () => {
		await openNotifications(EMPTY);
		await userEvent.click(page.getByRole('button', { name: 'Account menu for ada', exact: true }));

		await vi.waitFor(() => {
			const names = page
				.getByRole('menuitem')
				.elements()
				.map((item) => item.textContent.trim());
			expect(names).toEqual(['Your profile', 'Account settings', 'Sign out']);
		});
	});
});
