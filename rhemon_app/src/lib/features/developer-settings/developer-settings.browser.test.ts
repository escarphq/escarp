// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import {
	answerError,
	CSRF_TOKEN,
	installFakeApi,
	listWrites,
	type ApiAnswer,
	type ApiCall
} from '#lib/features/console/testing/fake-api.ts';
import { closePage, openPage, signInTestAccount } from '#lib/testing/page-harness.ts';
import BotCreate from './BotCreate.svelte';
import BotDetails from './BotDetails.svelte';
import {
	BOT_ID,
	createBotJson,
	createTokenJson,
	REQUEST_ID,
	RULES_VERSION,
	SECOND_TOKEN_ID,
	TOKEN_ID,
	TOKEN_SECRET
} from './bots.fixture.ts';
import DeveloperOverview from './DeveloperOverview.svelte';

const { goto } = vi.hoisted(() => ({ goto: vi.fn(() => Promise.resolve()) }));

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));
vi.mock('$app/navigation', () => ({
	goto,
	afterNavigate: () => {},
	beforeNavigate: () => {},
	onNavigate: () => {}
}));

const BOT_PATH = `/api/v1/bots/${BOT_ID}`;
const TOKENS_PATH = `${BOT_PATH}/tokens`;
const PASSWORD = 'correct horse battery staple';
const PHONE_WIDTH = 320;

let bot: Record<string, unknown>;
let currentRulesVersion: string | null;
let tokens: Record<string, unknown>[];
let calls: ApiCall[];

function serve(answers: Record<string, ApiAnswer> = {}): void {
	calls = installFakeApi({
		'GET /api/v1/account/bots': () =>
			Response.json({ bots: [bot], current_rules_version: currentRulesVersion }),
		[`GET ${BOT_PATH}`]: () => Response.json({ bot }),
		[`GET ${TOKENS_PATH}`]: () => Response.json({ tokens }),
		...answers
	});
}

async function openDetails(width = 1280): Promise<void> {
	await openPage(width, BotDetails, { botId: BOT_ID });
	await expect.element(page.getByRole('heading', { name: '@typo_fixbot' })).toBeVisible();
}

function listStoredValues(): string {
	const stored = [localStorage, sessionStorage].flatMap((storage) =>
		Object.keys(storage).map((key) => `${key}=${storage.getItem(key) ?? ''}`)
	);
	const inputs = [...document.querySelectorAll('input, textarea')].map(
		(field) => (field as HTMLInputElement).value
	);
	return [...stored, ...inputs, document.body.innerHTML, document.title].join('\n');
}

beforeEach(() => {
	signInTestAccount();
	bot = createBotJson();
	currentRulesVersion = RULES_VERSION;
	tokens = [];
	goto.mockClear();
});

afterEach(async () => {
	await closePage();
	vi.restoreAllMocks();
});

describe('the developer overview', () => {
	it('lists the bots with their state and says that no documentation is available yet', async () => {
		bot = createBotJson({ state: 'paused', active_tokens: 2 });
		serve();
		await openPage(PHONE_WIDTH, DeveloperOverview, {});

		const list = page.getByRole('list', { name: 'Your bots' });
		await expect
			.element(list.getByRole('link', { name: 'typo_fixbot' }))
			.toHaveAttribute('href', `/settings/developer/${BOT_ID}`);
		await expect.element(list.getByText('Paused')).toBeVisible();
		await expect.element(list.getByText(/2 active tokens/)).toBeVisible();
		await expect
			.element(page.getByRole('link', { name: 'Create bot' }))
			.toHaveAttribute('href', '/settings/developer/new');
		await expect
			.element(page.getByText('The developer documentation is not available yet.'))
			.toBeVisible();
		expect(document.documentElement.scrollWidth).toBeLessThanOrEqual(PHONE_WIDTH);
	});

	it('explains why no bot can be created while there are no rules to accept', async () => {
		currentRulesVersion = null;
		serve();
		await openPage(PHONE_WIDTH, DeveloperOverview, {});

		await expect.element(page.getByText('Creating bots is not available yet')).toBeVisible();
		await expect
			.element(page.getByRole('list', { name: 'Your bots' }).getByRole('link'))
			.toBeVisible();
		expect(page.getByRole('link', { name: 'Create bot' }).query()).toBeNull();
		expect(document.querySelector('[role="note"]')?.textContent).not.toMatch(/policy/i);
		expect(document.querySelector('a[href*="bot-policy"]')).toBeNull();
	});
});

describe('creating a bot', () => {
	async function fillBot(): Promise<void> {
		await userEvent.fill(page.getByLabelText('Username'), 'Typo_FixBot');
		await userEvent.fill(page.getByLabelText('Description'), '  Fixes common typos.  ');
	}

	it('requires the bot policy to be accepted', async () => {
		serve({
			'POST /api/v1/bots': () => Response.json({ bot: createBotJson() }, { status: 201 })
		});
		await openPage(1280, BotCreate, {});
		await fillBot();
		const consent = page.getByRole('checkbox', {
			name: 'I take responsibility for every edit this bot makes.'
		});

		await userEvent.click(page.getByRole('button', { name: 'Create bot' }));

		await expect.element(consent).toHaveFocus();
		await expect
			.element(consent)
			.toHaveAccessibleDescription(/Confirm that you take responsibility for this bot\./);
		expect(listWrites(calls)).toEqual([]);

		await userEvent.click(consent);
		await userEvent.click(page.getByRole('button', { name: 'Create bot' }));

		await vi.waitFor(() => expect(goto).toHaveBeenCalledWith(`/settings/developer/${BOT_ID}`));
		expect(listWrites(calls)).toEqual([
			{
				method: 'POST',
				path: '/api/v1/bots',
				csrfToken: CSRF_TOKEN,
				body: {
					username: 'typo_fixbot',
					description: 'Fixes common typos.',
					source_url: null,
					rules: { version: RULES_VERSION }
				}
			}
		]);
	});

	it('shows no form while there are no rules to accept', async () => {
		currentRulesVersion = null;
		serve();
		await openPage(1280, BotCreate, {});

		await expect.element(page.getByText('Creating bots is not available yet')).toBeVisible();
		expect(page.getByLabelText('Username').query()).toBeNull();
		expect(page.getByRole('button', { name: 'Create bot' }).query()).toBeNull();
		expect(listWrites(calls)).toEqual([]);
	});

	it('closes the form when the server stops accepting new bots', async () => {
		serve({ 'POST /api/v1/bots': () => answerError(409, 'bot_rules_unavailable') });
		await openPage(1280, BotCreate, {});
		await fillBot();
		await userEvent.click(
			page.getByRole('checkbox', { name: 'I take responsibility for every edit this bot makes.' })
		);

		await userEvent.click(page.getByRole('button', { name: 'Create bot' }));

		await expect.element(page.getByText('Creating bots is not available yet')).toBeVisible();
		expect(page.getByLabelText('Username').query()).toBeNull();
		expect(goto).not.toHaveBeenCalled();
	});

	it('explains the creation limit', async () => {
		serve({
			'POST /api/v1/bots': () =>
				Response.json(
					{ error: { code: 'creation_limit_reached', message: '' } },
					{ status: 429, headers: { 'Retry-After': '7200' } }
				)
		});
		await openPage(1280, BotCreate, {});
		await fillBot();
		await userEvent.click(page.getByRole('checkbox'));
		await userEvent.click(page.getByRole('button', { name: 'Create bot' }));

		await expect.element(page.getByText('The bot was not created')).toBeVisible();
		await expect
			.element(page.getByText(/maximum number of bots for now\. Try again in 2 hours\./))
			.toBeVisible();
		expect(goto).not.toHaveBeenCalled();
	});

	it('shows a taken username on the field', async () => {
		serve({ 'POST /api/v1/bots': () => answerError(409, 'username_taken') });
		await openPage(1280, BotCreate, {});
		await fillBot();
		await userEvent.click(page.getByRole('checkbox'));
		await userEvent.click(page.getByRole('button', { name: 'Create bot' }));

		await expect
			.element(page.getByLabelText('Username'))
			.toHaveAccessibleDescription(/already taken/);
	});
});

describe('the bot details', () => {
	it('shows a disabled bot without naming the moderator', async () => {
		bot = createBotJson({
			state: 'disabled',
			disabled: {
				disabled_at: '2026-12-21T09:00:00Z',
				disabled_by: null,
				reason: 'Edits far too fast'
			}
		});
		serve();
		await openDetails(PHONE_WIDTH);

		await expect
			.element(page.getByText(/^Disabled by the Rhemon moderation team on/))
			.toBeVisible();
		await expect.element(page.getByText('Reason: Edits far too fast')).toBeVisible();
		await expect.element(page.getByText(/Only the moderation team can enable/)).toBeVisible();
		await expect
			.element(page.getByRole('button', { name: 'Create token' }))
			.not.toBeInTheDocument();
		await expect
			.element(page.getByRole('button', { name: /^Request access/ }))
			.not.toBeInTheDocument();
		await expect.element(page.getByRole('button', { name: 'Pause bot' })).toBeVisible();
		expect(document.documentElement.scrollWidth).toBeLessThanOrEqual(PHONE_WIDTH);
	});

	it('pauses the bot and retires it after a confirmation', async () => {
		serve({
			[`PUT ${BOT_PATH}/pause`]: () => {
				bot = createBotJson({ state: 'paused', paused_at: '2026-12-22T10:00:00Z', version: 2 });
				return Response.json({ bot });
			},
			[`POST ${BOT_PATH}/retire`]: () => {
				bot = createBotJson({ state: 'retired', retired_at: '2026-12-22T11:00:00Z', version: 3 });
				return Response.json({ bot });
			}
		});
		await openDetails();

		await userEvent.click(page.getByRole('button', { name: 'Pause bot' }));
		await expect.element(page.getByText('The bot was paused.')).toBeVisible();
		await expect.element(page.getByRole('button', { name: 'Resume bot' })).toBeVisible();

		await userEvent.click(page.getByRole('button', { name: 'Retire bot' }));
		const dialog = page.getByRole('dialog');
		await expect.element(dialog).toHaveAccessibleDescription(/Retiring is permanent/);
		await userEvent.click(dialog.getByRole('button', { name: 'Retire permanently' }));

		await expect.element(page.getByText('The bot was retired.')).toBeVisible();
		await expect.element(page.getByText(/^Retired on/)).toBeVisible();
		await expect.element(page.getByRole('button', { name: 'Resume bot' })).not.toBeInTheDocument();
		expect(listWrites(calls).map(({ method, path }) => `${method} ${path}`)).toEqual([
			`PUT ${BOT_PATH}/pause`,
			`POST ${BOT_PATH}/retire`
		]);
	});

	it('reloads the bot after a conflicting change and keeps the edit', async () => {
		serve({ [`PATCH ${BOT_PATH}`]: () => answerError(409, 'bot_conflict') });
		await openDetails();
		bot = createBotJson({ description: 'Changed elsewhere.', version: 5 });

		await userEvent.fill(page.getByLabelText('Description'), 'Fixes typos in geology articles.');
		await userEvent.click(page.getByRole('button', { name: 'Save details' }));

		await expect.element(page.getByText('This bot was changed in the meantime')).toBeVisible();
		await expect
			.element(page.getByLabelText('Description'))
			.toHaveValue('Fixes typos in geology articles.');
		expect(listWrites(calls)[0].body).toMatchObject({ version: 1 });

		await userEvent.click(page.getByRole('button', { name: 'Save details' }));
		await vi.waitFor(() => expect(listWrites(calls)).toHaveLength(2));
		expect(listWrites(calls)[1].body).toMatchObject({ version: 5 });
	});

	it('shows when write access ended without naming the moderator', async () => {
		bot = createBotJson({
			ended_capabilities: [
				{
					capability: 'articles.edit',
					granted_at: '2026-12-20T12:00:00Z',
					ended_at: '2026-12-21T12:00:00Z',
					ended_by: null,
					note: 'Too many reverts in one hour.'
				}
			],
			last_decisions: [
				{
					id: REQUEST_ID,
					capability: 'articles.edit',
					reason: 'Fixes typos.',
					requested_at: '2026-12-20T11:00:00Z',
					decision: 'granted',
					decided_at: '2026-12-20T12:00:00Z',
					decided_by: null,
					note: 'Keep the rate low.'
				}
			]
		});
		serve({});
		await openDetails();

		await expect
			.element(page.getByText('Granted on December 20, 2026, ended on December 21, 2026.'))
			.toBeVisible();
		await expect
			.element(page.getByText('Note from the moderation team: Too many reverts in one hour.'))
			.toBeVisible();
		await expect
			.element(page.getByRole('button', { name: 'Request access for “Edit articles”' }))
			.toBeVisible();
		await expect.element(page.getByText(/Last request/)).not.toBeInTheDocument();
	});

	it('requests write access with a reason', async () => {
		bot = createBotJson({
			last_decisions: [
				{
					id: REQUEST_ID,
					capability: 'articles.edit',
					reason: 'First try',
					requested_at: '2026-12-20T11:00:00Z',
					decision: 'declined',
					decided_at: '2026-12-20T13:00:00Z',
					decided_by: null,
					note: 'Describe how you check the edits.'
				}
			]
		});
		serve({
			[`POST ${BOT_PATH}/capability-requests`]: ({ body }) => {
				const request = {
					id: '0198f2d0-0000-7000-8000-000000000799',
					capability: 'articles.edit',
					reason: (body as { reason: string }).reason,
					requested_at: '2026-12-22T10:00:00Z'
				};
				bot = { ...bot, open_requests: [request] };
				return Response.json({ request }, { status: 201 });
			}
		});
		await openDetails();
		await expect
			.element(page.getByText('Note from the moderation team: Describe how you check the edits.'))
			.toBeVisible();

		await userEvent.click(page.getByRole('button', { name: 'Request access for “Edit articles”' }));
		await userEvent.click(page.getByRole('button', { name: 'Send request' }));
		await expect
			.element(page.getByLabelText('Why does the bot need “Edit articles”?'))
			.toHaveAccessibleDescription(/Explain why the bot needs this access\./);
		await userEvent.fill(
			page.getByLabelText('Why does the bot need “Edit articles”?'),
			'Fixes typos. I review every run.'
		);
		await userEvent.click(page.getByRole('button', { name: 'Send request' }));

		await expect
			.element(page.getByText('Your request for “Edit articles” was sent to the moderation team.'))
			.toBeVisible();
		await expect.element(page.getByText(/^Requested on/)).toBeVisible();
		await expect
			.element(page.getByRole('button', { name: 'Request access for “Edit articles”' }))
			.not.toBeInTheDocument();
		await expect
			.element(page.getByRole('button', { name: 'Request access for “Create articles”' }))
			.toBeVisible();
		expect(listWrites(calls)).toEqual([
			{
				method: 'POST',
				path: `${BOT_PATH}/capability-requests`,
				csrfToken: CSRF_TOKEN,
				body: { capability: 'articles.edit', reason: 'Fixes typos. I review every run.' }
			}
		]);
	});
});

describe('a bot without consent to the current rules', () => {
	it('keeps its tokens revocable but offers no new tokens or requests', async () => {
		bot = createBotJson({ rules_version: '1', rules_accepted: false, active_tokens: 1 });
		tokens = [createTokenJson()];
		serve({ [`DELETE ${TOKENS_PATH}/${TOKEN_ID}`]: () => new Response(null, { status: 204 }) });
		await openDetails();

		await expect.element(page.getByText('New tokens and write access are on hold')).toBeVisible();
		await expect.element(page.getByText('Nightly run')).toBeVisible();
		expect(page.getByRole('button', { name: 'Create token' }).query()).toBeNull();
		expect(page.getByRole('button', { name: /^Request access/ }).query()).toBeNull();
		await expect.element(page.getByRole('button', { name: /^Revoke/ }).first()).toBeVisible();
		await expect.element(page.getByRole('button', { name: 'Pause bot' })).toBeVisible();
		expect(document.querySelector('[role="note"]')?.textContent).not.toMatch(/policy/i);
		expect(document.querySelector('a[href*="bot-policy"]')).toBeNull();
	});

	it('reloads the bot when the server refuses a request for missing consent', async () => {
		serve({
			[`POST ${BOT_PATH}/capability-requests`]: () => {
				bot = { ...bot, rules_accepted: false };
				return answerError(409, 'bot_rules_outdated');
			}
		});
		await openDetails();

		await userEvent.click(page.getByRole('button', { name: 'Request access for “Edit articles”' }));
		await userEvent.fill(
			page.getByLabelText('Why does the bot need “Edit articles”?'),
			'Fixes typos.'
		);
		await userEvent.click(page.getByRole('button', { name: 'Send request' }));

		await expect.element(page.getByText('New tokens and write access are on hold')).toBeVisible();
		expect(page.getByRole('button', { name: /^Request access/ }).query()).toBeNull();
	});
});

describe('tokens', () => {
	it('shows a new secret only once and forgets it after closing', async () => {
		bot = createBotJson({
			capabilities: [
				{
					capability: 'articles.edit',
					granted_at: '2026-12-20T12:00:00Z',
					granted_by: null,
					note: null
				}
			]
		});
		serve({
			[`POST ${TOKENS_PATH}`]: () => {
				const token = createTokenJson({ scopes: ['articles.edit'] });
				tokens = [token];
				return Response.json({ token, secret: TOKEN_SECRET }, { status: 201 });
			}
		});
		const writeText = vi.spyOn(navigator.clipboard, 'writeText').mockResolvedValue();
		await openDetails();
		await expect.element(page.getByText('This bot has no tokens.')).toBeVisible();

		await userEvent.click(page.getByRole('button', { name: 'Create token' }));
		const dialog = page.getByRole('dialog');
		await expect
			.element(dialog.getByRole('checkbox', { name: 'Create articles' }))
			.not.toBeInTheDocument();
		await expect.element(dialog.getByLabelText('Valid for')).toHaveValue('90');
		await userEvent.fill(dialog.getByLabelText('Name'), 'Nightly run');
		await userEvent.click(dialog.getByRole('checkbox', { name: 'Edit articles' }));
		await userEvent.fill(dialog.getByLabelText('Current password'), PASSWORD);
		await userEvent.click(dialog.getByRole('button', { name: 'Create token' }));

		const secret = dialog.getByLabelText('Token', { exact: true });
		await expect.element(dialog.getByRole('heading', { name: 'Token created' })).toBeVisible();
		await expect.element(dialog.getByText('Copy the token now')).toBeVisible();
		await expect.element(secret).toHaveValue(TOKEN_SECRET);
		await expect.element(secret).toHaveFocus();
		await expect.element(secret).toHaveAttribute('readonly');
		await expect.element(secret).toHaveAttribute('autocomplete', 'off');
		await expect.element(secret).toHaveAttribute('spellcheck', 'false');
		await userEvent.click(dialog.getByRole('button', { name: 'Copy Token' }));
		await expect.element(dialog.getByText('Copied.')).toBeVisible();
		expect(writeText).toHaveBeenCalledWith(TOKEN_SECRET);
		expect(listWrites(calls)).toEqual([
			{
				method: 'POST',
				path: TOKENS_PATH,
				csrfToken: CSRF_TOKEN,
				body: {
					name: 'Nightly run',
					scopes: ['articles.edit'],
					expires_in_days: 90,
					current_password: PASSWORD
				}
			}
		]);
		expect(listStoredValues()).not.toContain(PASSWORD);
		expect(listStoredValues()).toContain(TOKEN_SECRET);

		await userEvent.click(dialog.getByRole('button', { name: 'Done' }));

		await expect.element(page.getByRole('dialog')).not.toBeInTheDocument();
		await expect.element(page.getByText('The token “Nightly run” was created.')).toBeVisible();
		await expect.element(page.getByText('Scopes: Edit articles · Ends in c0de')).toBeVisible();
		expect(listStoredValues()).not.toContain(TOKEN_SECRET);
		expect(listStoredValues()).not.toContain(TOKEN_SECRET.slice(4, 40));
		expect(location.href).not.toContain(TOKEN_SECRET);
	});

	it('clears the password after a wrong one and warns about tokens without expiry', async () => {
		serve({ [`POST ${TOKENS_PATH}`]: () => answerError(400, 'incorrect_password') });
		await openDetails();
		await userEvent.click(page.getByRole('button', { name: 'Create token' }));
		const dialog = page.getByRole('dialog');

		await expect
			.element(dialog.getByText('This bot has no write access yet, so the token can only read.'))
			.toBeVisible();
		await userEvent.fill(dialog.getByLabelText('Name'), 'Reader');
		await userEvent.selectOptions(dialog.getByLabelText('Valid for'), 'No expiry');
		await expect.element(dialog.getByText('This token never expires')).toBeVisible();
		await userEvent.fill(dialog.getByLabelText('Current password'), 'wrong password');
		await userEvent.click(dialog.getByRole('button', { name: 'Create token' }));

		const password = dialog.getByLabelText('Current password');
		await expect
			.element(password)
			.toHaveAccessibleDescription(/The current password is incorrect\./);
		await expect.element(password).toHaveValue('');
		expect(listWrites(calls)[0].body).toMatchObject({ scopes: [], expires_in_days: null });
		expect(listStoredValues()).not.toContain('wrong password');
	});

	it('explains the token limit', async () => {
		serve({ [`POST ${TOKENS_PATH}`]: () => answerError(409, 'token_limit_reached') });
		await openDetails();
		await userEvent.click(page.getByRole('button', { name: 'Create token' }));
		const dialog = page.getByRole('dialog');
		await userEvent.fill(dialog.getByLabelText('Name'), 'Sixth');
		await userEvent.fill(dialog.getByLabelText('Current password'), PASSWORD);
		await userEvent.click(dialog.getByRole('button', { name: 'Create token' }));

		await expect.element(dialog.getByText('The token was not created')).toBeVisible();
		await expect
			.element(dialog.getByText(/already has the maximum number of active tokens/))
			.toBeVisible();
		await expect.element(dialog.getByLabelText('Current password')).toHaveValue('');
	});

	it('revokes a token and all tokens after a confirmation', async () => {
		tokens = [
			createTokenJson(),
			createTokenJson({ id: SECOND_TOKEN_ID, name: 'Backup', last_four: 'beef' })
		];
		serve({
			[`DELETE ${TOKENS_PATH}/${TOKEN_ID}`]: () => {
				tokens = [
					createTokenJson({
						state: 'revoked',
						revoked_at: '2026-12-22T10:00:00Z',
						revocation_reason: 'owner'
					}),
					tokens[1]
				];
				return new Response(null, { status: 204 });
			},
			[`DELETE ${TOKENS_PATH}`]: () => Response.json({ revoked: 1 })
		});
		await openDetails();

		await userEvent.click(page.getByRole('button', { name: 'Revoke the token “Nightly run”' }));
		const dialog = page.getByRole('dialog');
		await expect
			.element(dialog.getByRole('heading', { name: 'Revoke “Nightly run”?' }))
			.toBeVisible();
		await userEvent.click(dialog.getByRole('button', { name: 'Cancel' }));
		await expect.element(page.getByRole('dialog')).not.toBeInTheDocument();
		expect(listWrites(calls)).toEqual([]);

		await userEvent.click(page.getByRole('button', { name: 'Revoke the token “Nightly run”' }));
		await userEvent.click(page.getByRole('dialog').getByRole('button', { name: 'Revoke' }));

		await expect.element(page.getByText('The token “Nightly run” was revoked.')).toBeVisible();
		await expect.element(page.getByText(/Revoked by you/)).toBeVisible();
		await expect
			.element(page.getByRole('button', { name: 'Revoke the token “Nightly run”' }))
			.not.toBeInTheDocument();

		await userEvent.click(page.getByRole('button', { name: 'Revoke all tokens' }));
		await expect
			.element(page.getByRole('dialog'))
			.toHaveAccessibleDescription(/Requests made with the 1 active token are rejected/);
		await userEvent.click(
			page.getByRole('dialog').getByRole('button', { name: 'Revoke all tokens' })
		);

		await expect.element(page.getByText('1 token was revoked.')).toBeVisible();
		expect(listWrites(calls)).toMatchObject([
			{ method: 'DELETE', path: `${TOKENS_PATH}/${TOKEN_ID}`, csrfToken: CSRF_TOKEN },
			{ method: 'DELETE', path: TOKENS_PATH, csrfToken: CSRF_TOKEN }
		]);
	});
});
