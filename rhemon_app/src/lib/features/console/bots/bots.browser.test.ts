// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import { page as appPage } from '$app/state';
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
import BotDetails from './BotDetails.svelte';
import BotsOverview from './BotsOverview.svelte';

const BOT_ID = '0198f2d0-0000-7000-8000-000000000a01';
const REQUEST_ID = '0198f2d0-0000-7000-8000-000000000a11';
const OWNER_ID = '0198f2d0-0000-7000-8000-000000000201';
const BOT_PATH = `/api/v1/bots/${BOT_ID}`;

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

let calls: ApiCall[];
let bot: Record<string, unknown>;
const initialRoute = appPage.route;

function createBot(changes: Record<string, unknown> = {}) {
	return {
		id: BOT_ID,
		username: 'typobot',
		owner: { id: OWNER_ID, username: 'grace' },
		description: 'Fixes common typos.',
		source_url: 'https://example.org/typobot',
		state: 'active',
		paused_at: null,
		disabled: null,
		retired_at: null,
		capabilities: [],
		open_requests: [
			{
				id: REQUEST_ID,
				capability: 'articles.edit',
				reason: 'Fix spelling in existing articles',
				requested_at: '2026-12-20T09:00:00Z'
			}
		],
		last_decisions: [
			{
				id: '0198f2d0-0000-7000-8000-000000000a12',
				capability: 'articles.create',
				reason: 'Stubs',
				requested_at: '2026-12-18T09:00:00Z',
				decision: 'declined',
				decided_at: '2026-12-19T09:00:00Z',
				decided_by: null,
				note: 'Not needed yet'
			}
		],
		active_tokens: 2,
		last_used_at: null,
		rules_version: '1',
		rules_accepted: true,
		created_at: '2026-12-17T10:00:00Z',
		version: 3,
		...changes
	};
}

function serve(permissions: string[], answers: Record<string, ApiAnswer> = {}): void {
	calls = installFakeApi({
		'GET /api/v1/account/permissions': answerPermissions(permissions),
		'GET /api/v1/bots': () => Response.json({ bots: [bot], next_cursor: null }),
		[`GET ${BOT_PATH}`]: () => Response.json({ bot }),
		...answers
	});
}

beforeEach(() => {
	bot = createBot();
	appPage.route = { id: '/console/bots/[bot]' };
});

afterEach(async () => {
	appPage.route = initialRoute;
	await closePage();
});

describe('the bot list', () => {
	it('is only offered with the permission to manage bots', async () => {
		appPage.route = { id: '/console/bots' };
		serve(['media.remove']);
		await openConsolePage(1280, BotsOverview, {});

		await expect.element(page.getByText('No access')).toBeVisible();
		expect(calls.some(({ path }) => path.startsWith('/api/v1/bots'))).toBe(false);
	});

	it('lists bots and filters by open requests and owner', async () => {
		appPage.route = { id: '/console/bots' };
		serve(['bots.manage']);
		await openConsolePage(320, BotsOverview, {});

		await expect.element(page.getByRole('link', { name: 'typobot' })).toBeVisible();
		await expect.element(page.getByText('1 open request')).toBeVisible();
		await userEvent.selectOptions(
			page.getByLabelText('Capability requests'),
			'Only with open requests'
		);
		await userEvent.click(page.getByRole('button', { name: 'Only bots of grace' }));

		await vi.waitFor(() =>
			expect(calls.map(({ path }) => path)).toContain(
				`/api/v1/bots?limit=25&request=open&owner=${OWNER_ID}`
			)
		);
		expect(document.documentElement.scrollWidth).toBe(320);
	});
});

describe('the bot details', () => {
	it('grants a requested capability with a note after a confirmation', async () => {
		serve(['bots.manage'], {
			[`PUT ${BOT_PATH}/grants/articles.edit`]: () => {
				bot = createBot({
					open_requests: [],
					capabilities: [
						{
							capability: 'articles.edit',
							granted_at: '2026-12-22T10:00:00Z',
							granted_by: { id: OWN_ACCOUNT_ID, username: 'ada' },
							note: 'Welcome'
						}
					]
				});
				return Response.json({ bot });
			}
		});
		await openConsolePage(1280, BotDetails, { botId: BOT_ID });
		await expect.element(page.getByText('Fix spelling in existing articles')).toBeVisible();
		await expect
			.element(page.getByRole('columnheader', { name: 'Request decision' }))
			.toBeVisible();

		const requests = page.getByRole('list', { name: 'Open requests' });
		await userEvent.click(requests.getByRole('button', { name: 'Grant: Edit articles' }));
		const dialog = page.getByRole('dialog');
		await expect.element(dialog).toHaveAccessibleDescription(/closed as granted/);
		await userEvent.fill(dialog.getByLabelText('Note to the owner (optional)'), ' Welcome ');
		await userEvent.click(dialog.getByRole('button', { name: 'Grant' }));

		await expect.element(page.getByText('typobot now holds “Edit articles”.')).toBeVisible();
		await expect.element(page.getByText('There is no open request.')).toBeVisible();
		await vi.waitFor(() => expect(document.activeElement?.textContent).toBe('typobot'));
		expect(listWrites(calls)).toEqual([
			{
				method: 'PUT',
				path: `${BOT_PATH}/grants/articles.edit`,
				csrfToken: CSRF_TOKEN,
				body: { note: 'Welcome' }
			}
		]);
	});

	it('hides granting and enabling for the own bot', async () => {
		bot = createBot({
			owner: { id: OWN_ACCOUNT_ID, username: 'ada' },
			state: 'disabled',
			disabled: { disabled_at: '2026-12-21T10:00:00Z', disabled_by: null, reason: 'Spam' }
		});
		serve(['bots.manage']);
		await openConsolePage(1280, BotDetails, { botId: BOT_ID });

		await expect.element(page.getByText('This is your own bot')).toBeVisible();
		await expect.element(page.getByRole('button', { name: /^Decline/ })).toBeVisible();
		expect(page.getByRole('button', { name: /^Grant/ }).elements()).toEqual([]);
		expect(page.getByRole('button', { name: 'Enable bot' }).elements()).toEqual([]);
	});

	it('offers no grants without consent to the current rules', async () => {
		bot = createBot({ rules_accepted: false });
		serve(['bots.manage']);
		await openConsolePage(1280, BotDetails, { botId: BOT_ID });

		await expect.element(page.getByText('No valid consent to the rules for bots')).toBeVisible();
		await expect.element(page.getByRole('button', { name: /^Decline/ })).toBeVisible();
		expect(page.getByRole('button', { name: /^Grant/ }).elements()).toEqual([]);
		expect(listWrites(calls)).toEqual([]);
	});

	it('disables a bot only with a reason and never names the owner as moderator', async () => {
		serve(['bots.manage'], {
			[`POST ${BOT_PATH}/disable`]: () => {
				bot = createBot({
					state: 'disabled',
					disabled: { disabled_at: '2026-12-22T10:00:00Z', disabled_by: null, reason: 'Spam' }
				});
				return Response.json({ bot });
			}
		});
		await openConsolePage(390, BotDetails, { botId: BOT_ID });
		await userEvent.click(page.getByRole('button', { name: 'Disable bot' }));
		const dialog = page.getByRole('dialog');
		await userEvent.click(dialog.getByRole('button', { name: 'Disable bot' }));
		await expect.element(dialog.getByText(/Enter a text\./)).toBeVisible();
		expect(listWrites(calls)).toEqual([]);

		await userEvent.fill(dialog.getByLabelText('Reason shown to the owner'), 'Spam');
		await userEvent.click(dialog.getByRole('button', { name: 'Disable bot' }));

		await expect.element(page.getByText('typobot is disabled.')).toBeVisible();
		const disablement = page.getByRole('definition').filter({ hasText: 'Unknown account' });
		await expect.element(disablement.first()).toBeVisible();
		await expect.element(page.getByRole('button', { name: 'Enable bot' })).toBeVisible();
		expect(listWrites(calls).at(0)?.body).toEqual({ reason: 'Spam' });
		expect(document.documentElement.scrollWidth).toBe(390);
	});

	it('explains that a bot was retired meanwhile and reloads it', async () => {
		serve(['bots.manage'], {
			[`POST ${BOT_PATH}/capability-requests/${REQUEST_ID}/decline`]: () => {
				bot = createBot({
					state: 'retired',
					retired_at: '2026-12-22T09:00:00Z',
					open_requests: [],
					active_tokens: 0
				});
				return answerError(409, 'bot_retired');
			}
		});
		await openConsolePage(1280, BotDetails, { botId: BOT_ID });
		await userEvent.click(page.getByRole('button', { name: 'Decline: Edit articles' }));
		const dialog = page.getByRole('dialog');
		await userEvent.fill(dialog.getByLabelText('Note to the owner'), 'Not now');
		await userEvent.click(dialog.getByRole('button', { name: 'Decline' }));

		await expect.element(dialog.getByText(/retired and can no longer be changed/)).toBeVisible();
		await expect.element(page.getByText(/retired permanently/)).toBeVisible();
	});

	it('revokes a capability with a note and lists it as ended', async () => {
		bot = createBot({
			open_requests: [],
			capabilities: [
				{
					capability: 'articles.edit',
					granted_at: '2026-12-20T10:00:00Z',
					granted_by: { id: OWN_ACCOUNT_ID, username: 'ada' },
					note: null
				}
			]
		});
		serve(['bots.manage'], {
			[`DELETE ${BOT_PATH}/grants/articles.edit`]: () => {
				bot = createBot({
					open_requests: [],
					ended_capabilities: [
						{
							capability: 'articles.edit',
							granted_at: '2026-12-20T10:00:00Z',
							ended_at: '2026-12-22T10:00:00Z',
							ended_by: { id: OWN_ACCOUNT_ID, username: 'ada' },
							note: 'Too many reverts'
						}
					]
				});
				return Response.json({ bot });
			}
		});
		await openConsolePage(1280, BotDetails, { botId: BOT_ID });
		expect(page.getByRole('list', { name: 'Ended capabilities' }).elements()).toEqual([]);

		await userEvent.click(page.getByRole('button', { name: 'Revoke: Edit articles' }));
		const dialog = page.getByRole('dialog');
		await expect.element(dialog).toHaveAccessibleDescription(/The owner sees the note/);
		await userEvent.fill(dialog.getByLabelText('Note to the owner (optional)'), 'Too many reverts');
		await userEvent.click(dialog.getByRole('button', { name: 'Revoke' }));

		await expect.element(page.getByText('typobot no longer holds “Edit articles”.')).toBeVisible();
		const ended = page.getByRole('list', { name: 'Ended capabilities' });
		await expect.element(ended.getByText('Too many reverts')).toBeVisible();
		await expect.element(ended.getByRole('link', { name: 'ada' })).toBeVisible();
		expect(listWrites(calls)).toEqual([
			{
				method: 'DELETE',
				path: `${BOT_PATH}/grants/articles.edit`,
				csrfToken: CSRF_TOKEN,
				body: { note: 'Too many reverts' }
			}
		]);
	});

	it('shows the refusal to grant capabilities to the own bot', async () => {
		serve(['bots.manage'], {
			[`PUT ${BOT_PATH}/grants/articles.edit`]: () => answerError(403, 'cannot_grant_own_bot')
		});
		await openConsolePage(1280, BotDetails, { botId: BOT_ID });
		const requests = page.getByRole('list', { name: 'Open requests' });
		await userEvent.click(requests.getByRole('button', { name: 'Grant: Edit articles' }));
		const dialog = page.getByRole('dialog');
		await userEvent.click(dialog.getByRole('button', { name: 'Grant' }));

		await expect
			.element(dialog.getByText(/cannot grant capabilities to your own bot/))
			.toBeVisible();
		expect(listWrites(calls)).toHaveLength(1);
	});

	it('shows the refusal to enable the own bot', async () => {
		bot = createBot({
			state: 'disabled',
			disabled: { disabled_at: '2026-12-21T10:00:00Z', disabled_by: null, reason: 'Spam' }
		});
		serve(['bots.manage'], {
			[`POST ${BOT_PATH}/enable`]: () => answerError(403, 'cannot_enable_own_bot')
		});
		await openConsolePage(1280, BotDetails, { botId: BOT_ID });
		await userEvent.click(page.getByRole('button', { name: 'Enable bot' }));
		const dialog = page.getByRole('dialog');
		await userEvent.click(dialog.getByRole('button', { name: 'Enable bot' }));

		await expect.element(dialog.getByText(/cannot enable your own bot/)).toBeVisible();
		expect(listWrites(calls)).toHaveLength(1);
	});

	it('revokes every token after stating the effect', async () => {
		serve(['bots.manage'], {
			[`DELETE ${BOT_PATH}/tokens`]: () => {
				bot = createBot({ active_tokens: 0 });
				return Response.json({ revoked: 2 });
			}
		});
		await openConsolePage(1280, BotDetails, { botId: BOT_ID });
		await userEvent.click(page.getByRole('button', { name: 'Revoke all tokens' }));
		const dialog = page.getByRole('dialog');
		await expect.element(dialog).toHaveAccessibleDescription(/2 active tokens stop working/);
		await userEvent.click(dialog.getByRole('button', { name: 'Revoke all tokens' }));

		await expect.element(page.getByText('Every token of typobot was revoked.')).toBeVisible();
		expect(listWrites(calls)).toEqual([
			{ method: 'DELETE', path: `${BOT_PATH}/tokens`, csrfToken: CSRF_TOKEN, body: undefined }
		]);
	});
});
