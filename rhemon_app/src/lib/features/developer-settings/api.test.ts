// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import { CSRF_TOKEN, installFakeApi, listWrites } from '#lib/features/console/testing/fake-api.ts';
import {
	createBot,
	createBotToken,
	loadOwnBots,
	readBot,
	readBotToken,
	requestCapability,
	revokeAllBotTokens,
	revokeBotToken,
	updateBot
} from './api.ts';
import {
	BOT_ID,
	createBotJson,
	createTokenJson,
	REQUEST_ID,
	TOKEN_ID,
	TOKEN_SECRET
} from './bots.fixture.ts';

const BOT_PATH = `/api/v1/bots/${BOT_ID}`;

afterEach(() => {
	vi.unstubAllGlobals();
});

describe('readBot', () => {
	it('reads the owner view without any moderator', () => {
		const bot = readBot(
			createBotJson({
				state: 'disabled',
				paused_at: '2026-12-21T08:00:00Z',
				disabled: {
					disabled_at: '2026-12-21T09:00:00Z',
					disabled_by: null,
					reason: 'Edits too fast'
				},
				capabilities: [
					{
						capability: 'articles.edit',
						granted_at: '2026-12-20T12:00:00Z',
						granted_by: null,
						note: 'Keep the rate low.'
					}
				],
				last_decisions: [
					{
						id: REQUEST_ID,
						capability: 'articles.create',
						reason: 'New stubs',
						requested_at: '2026-12-20T11:00:00Z',
						decision: 'declined',
						decided_at: '2026-12-20T13:00:00Z',
						decided_by: null,
						note: null
					}
				]
			})
		);

		expect(bot).toMatchObject({
			id: BOT_ID,
			state: 'disabled',
			pausedAt: '2026-12-21T08:00:00Z',
			disabled: { disabledAt: '2026-12-21T09:00:00Z', reason: 'Edits too fast' },
			capabilities: [
				{
					capability: 'articles.edit',
					grantedAt: '2026-12-20T12:00:00Z',
					note: 'Keep the rate low.'
				}
			],
			lastDecisions: [{ capability: 'articles.create', decision: 'declined', note: null }]
		});
		expect(JSON.stringify(bot)).not.toContain('disabledBy');
		expect(JSON.stringify(bot)).not.toContain('grantedBy');
	});

	it('reads ended grants without the account that ended them', () => {
		const bot = readBot(
			createBotJson({
				ended_capabilities: [
					{
						capability: 'articles.edit',
						granted_at: '2026-12-20T12:00:00Z',
						ended_at: '2026-12-21T12:00:00Z',
						ended_by: { id: '0198f2d0-0000-7000-8000-000000000040', username: 'mod' },
						note: 'Too many reverts.'
					}
				]
			})
		);

		expect(bot?.endedCapabilities).toEqual([
			{
				capability: 'articles.edit',
				grantedAt: '2026-12-20T12:00:00Z',
				endedAt: '2026-12-21T12:00:00Z',
				note: 'Too many reverts.'
			}
		]);
		expect(JSON.stringify(bot)).not.toContain('mod');
	});

	it.each([
		[true, true],
		[false, false],
		['true', false],
		[undefined, false]
	])('reads the consent %j as accepted %j', (accepted, expected) => {
		expect(readBot(createBotJson({ rules_accepted: accepted }))?.rulesAccepted).toBe(expected);
	});

	it('reads a bot from a server that does not report ended grants yet', () => {
		const withoutEnded = createBotJson();
		delete withoutEnded.ended_capabilities;
		expect(readBot(withoutEnded)?.endedCapabilities).toEqual([]);
	});

	it.each([
		{ state: 'sleeping' },
		{ version: '1' },
		{ disabled: { disabled_at: 'later', reason: '' } },
		{
			capabilities: [{ capability: 'roles.manage', granted_at: '2026-12-20T12:00:00Z', note: null }]
		},
		{ open_requests: [{ id: REQUEST_ID, capability: 'articles.edit', reason: 'x' }] },
		{ source_url: undefined }
	])('rejects %j', (changes) => {
		expect(readBot(createBotJson(changes))).toBeNull();
	});
});

describe('readBotToken', () => {
	it('reads a revoked token', () => {
		expect(
			readBotToken(
				createTokenJson({
					scopes: ['articles.edit'],
					state: 'revoked',
					revoked_at: '2026-12-22T09:00:00Z',
					revocation_reason: 'password_change'
				})
			)
		).toMatchObject({
			id: TOKEN_ID,
			scopes: ['articles.edit'],
			state: 'revoked',
			lastFour: 'c0de',
			revocationReason: 'password_change'
		});
	});

	it.each([{ scopes: ['articles.delete'] }, { state: 'paused' }, { revocation_reason: 'lost' }])(
		'rejects %j',
		(changes) => {
			expect(readBotToken(createTokenJson(changes))).toBeNull();
		}
	);
});

describe('loadOwnBots', () => {
	it.each([
		['2027-01-15', '2027-01-15'],
		[null, null],
		[undefined, null],
		[1, null]
	])('reads the current rules version %j as %j', async (version, expected) => {
		installFakeApi({
			'GET /api/v1/account/bots': () =>
				Response.json({ bots: [createBotJson()], current_rules_version: version })
		});

		const result = await loadOwnBots();

		expect(result.ok && result.value.currentRulesVersion).toBe(expected);
		expect(result.ok && result.value.bots.map(({ id }) => id)).toEqual([BOT_ID]);
	});
});

describe('requests', () => {
	it('creates a bot with the current rules version', async () => {
		const calls = installFakeApi({
			'POST /api/v1/bots': () => Response.json({ bot: createBotJson() }, { status: 201 })
		});

		const result = await createBot(
			{ username: 'typo_fixbot', description: 'Fixes common typos.', sourceUrl: null },
			'2027-01-15'
		);

		expect(result.ok).toBe(true);
		expect(listWrites(calls)).toEqual([
			{
				method: 'POST',
				path: '/api/v1/bots',
				csrfToken: CSRF_TOKEN,
				body: {
					username: 'typo_fixbot',
					description: 'Fixes common typos.',
					source_url: null,
					rules: { version: '2027-01-15' }
				}
			}
		]);
	});

	it('sends the version with a change', async () => {
		const calls = installFakeApi({
			[`PATCH ${BOT_PATH}`]: () => Response.json({ bot: createBotJson() })
		});

		await updateBot(BOT_ID, 4, { description: 'New', sourceUrl: 'https://example.org/bot' });

		expect(listWrites(calls)[0].body).toEqual({
			version: 4,
			description: 'New',
			source_url: 'https://example.org/bot'
		});
	});

	it('creates a token without expiry and returns the secret once', async () => {
		const calls = installFakeApi({
			[`POST ${BOT_PATH}/tokens`]: () =>
				Response.json({ token: createTokenJson(), secret: TOKEN_SECRET }, { status: 201 })
		});

		const result = await createBotToken(BOT_ID, {
			name: 'Nightly run',
			scopes: ['articles.edit'],
			expiresInDays: null,
			currentPassword: 'correct horse battery staple'
		});

		expect(result).toMatchObject({ ok: true, value: { secret: TOKEN_SECRET } });
		expect(listWrites(calls)[0].body).toEqual({
			name: 'Nightly run',
			scopes: ['articles.edit'],
			expires_in_days: null,
			current_password: 'correct horse battery staple'
		});
	});

	it('rejects a secret in an unexpected format', async () => {
		installFakeApi({
			[`POST ${BOT_PATH}/tokens`]: () =>
				Response.json({ token: createTokenJson(), secret: 'rbt_short' }, { status: 201 })
		});

		const result = await createBotToken(BOT_ID, {
			name: 'Nightly run',
			scopes: [],
			expiresInDays: 90,
			currentPassword: 'secret'
		});

		expect(result).toMatchObject({ ok: false, failure: { code: 'unexpected_response' } });
		expect(JSON.stringify(result)).not.toContain('rbt_short');
	});

	it('requests a capability and revokes tokens', async () => {
		const calls = installFakeApi({
			[`POST ${BOT_PATH}/capability-requests`]: () =>
				Response.json(
					{
						request: {
							id: REQUEST_ID,
							capability: 'articles.edit',
							reason: 'Typo fixes',
							requested_at: '2026-12-22T10:00:00Z'
						}
					},
					{ status: 201 }
				),
			[`DELETE ${BOT_PATH}/tokens/${TOKEN_ID}`]: () => new Response(null, { status: 204 }),
			[`DELETE ${BOT_PATH}/tokens`]: () => Response.json({ revoked: 2 })
		});

		await expect(requestCapability(BOT_ID, 'articles.edit', 'Typo fixes')).resolves.toMatchObject({
			ok: true,
			value: { id: REQUEST_ID, capability: 'articles.edit' }
		});
		await expect(revokeBotToken(BOT_ID, TOKEN_ID)).resolves.toEqual({ ok: true, value: null });
		await expect(revokeAllBotTokens(BOT_ID)).resolves.toEqual({ ok: true, value: 2 });
		expect(listWrites(calls).map(({ method, path, body }) => ({ method, path, body }))).toEqual([
			{
				method: 'POST',
				path: `${BOT_PATH}/capability-requests`,
				body: { capability: 'articles.edit', reason: 'Typo fixes' }
			},
			{ method: 'DELETE', path: `${BOT_PATH}/tokens/${TOKEN_ID}`, body: undefined },
			{ method: 'DELETE', path: `${BOT_PATH}/tokens`, body: undefined }
		]);
	});
});
