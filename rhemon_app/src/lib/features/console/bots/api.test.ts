// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import { listBotActions } from './actions.ts';
import {
	createBotQuery,
	grantBotCapability,
	readBot,
	readBotSourceLink,
	revokeBotCapability
} from './api.ts';
import { readModerationText } from './moderation-text.ts';

const OWNER_ID = 'owner-1';
const MODERATOR_ID = 'moderator-1';

const listed = {
	id: 'b1',
	username: 'typobot',
	owner: { id: OWNER_ID, username: 'grace' },
	description: 'Fixes typos.',
	source_url: null,
	state: 'disabled',
	paused_at: null,
	disabled: {
		disabled_at: '2026-12-21T10:00:00Z',
		disabled_by: null,
		reason: 'Too many edits'
	},
	retired_at: null,
	capabilities: [
		{
			capability: 'articles.edit',
			granted_at: '2026-12-20T10:00:00Z',
			granted_by: { id: MODERATOR_ID, username: 'ada' },
			note: null
		}
	],
	open_requests: [
		{
			id: 'r1',
			capability: 'articles.create',
			reason: 'New stubs',
			requested_at: '2026-12-20T09:00:00Z'
		}
	],
	last_decisions: [],
	active_tokens: 2,
	last_used_at: null,
	rules_version: '1',
	rules_accepted: true,
	created_at: '2026-12-19T10:00:00Z',
	version: 4,
	ended_capabilities: [
		{
			capability: 'articles.create',
			granted_at: '2026-12-19T11:00:00Z',
			ended_at: '2026-12-19T12:00:00Z',
			ended_by: null,
			note: 'Too fast'
		}
	],
	tokens_rotated_at: null
};

afterEach(() => vi.unstubAllGlobals());

describe('readBot', () => {
	it('reads the moderation view and ignores additional fields', () => {
		const bot = readBot(listed);
		expect(bot).toMatchObject({
			id: 'b1',
			state: 'disabled',
			disabled: { disabledBy: null, reason: 'Too many edits' },
			capabilities: [{ capability: 'articles.edit', grantedBy: { username: 'ada' } }],
			openRequests: [{ id: 'r1', capability: 'articles.create' }],
			activeTokens: 2,
			endedCapabilities: [
				{
					capability: 'articles.create',
					grantedAt: '2026-12-19T11:00:00Z',
					endedAt: '2026-12-19T12:00:00Z',
					endedBy: null,
					note: 'Too fast'
				}
			]
		});
		expect(bot).not.toHaveProperty('tokensRotatedAt');
	});

	it('reads a missing list of ended capabilities as empty', () => {
		const older: Record<string, unknown> = { ...listed };
		delete older.ended_capabilities;
		expect(readBot(older)?.endedCapabilities).toEqual([]);
		expect(readBot({ ...listed, ended_capabilities: [{ capability: 'x' }] })).toBeNull();
	});

	it('rejects incomplete bots', () => {
		expect(readBot({ ...listed, state: 'sleeping' })).toBeNull();
		expect(readBot({ ...listed, disabled: { reason: 'x' } })).toBeNull();
		expect(readBot({ ...listed, active_tokens: -1 })).toBeNull();
	});
});

describe('listBotActions', () => {
	it('hides granting and enabling for the own bot', () => {
		const bot = readBot(listed);
		if (bot === null) throw new Error('unreadable bot');
		expect(listBotActions(bot, MODERATOR_ID)).toMatchObject({
			grantable: ['articles.create'],
			grantRequests: true,
			enable: true,
			disable: false
		});
		expect(listBotActions(bot, OWNER_ID)).toMatchObject({
			grantable: [],
			grantRequests: false,
			enable: false,
			decline: true,
			retire: true
		});
	});

	it('offers no grants without consent to the current rules', () => {
		const bot = readBot({ ...listed, rules_accepted: false });
		if (bot === null) throw new Error('unreadable bot');
		expect(bot.rulesAccepted).toBe(false);
		expect(listBotActions(bot, MODERATOR_ID)).toMatchObject({
			grantable: [],
			grantRequests: false,
			revoke: true,
			decline: true,
			enable: true,
			revokeTokens: true,
			retire: true
		});
	});

	it('offers nothing for a retired bot', () => {
		const bot = readBot({ ...listed, state: 'retired', retired_at: '2026-12-22T10:00:00Z' });
		if (bot === null) throw new Error('unreadable bot');
		expect(listBotActions(bot, MODERATOR_ID)).toEqual({
			grantable: [],
			revoke: false,
			decline: false,
			grantRequests: false,
			disable: false,
			enable: false,
			retire: false,
			revokeTokens: false
		});
	});
});

describe('createBotQuery', () => {
	it('adds only the filters that are set', () => {
		expect(createBotQuery({ state: null, openRequests: false, owner: null }, null)).toBe(
			'limit=25'
		);
		expect(
			createBotQuery(
				{ state: 'active', openRequests: true, owner: { id: OWNER_ID, username: 'grace' } },
				'c'
			)
		).toBe('limit=25&state=active&request=open&owner=owner-1&cursor=c');
	});
});

describe('the capability writes', () => {
	it('send a note only when one was given', async () => {
		const sent: { method: string; path: string; body: unknown }[] = [];
		vi.stubGlobal('fetch', (path: string, init?: RequestInit) => {
			if (path === '/api/v1/auth/session') {
				return Promise.resolve(Response.json({ csrf_token: 't' }));
			}
			sent.push({ method: init?.method ?? 'GET', path, body: init?.body });
			return Promise.resolve(Response.json({ bot: listed }));
		});

		await grantBotCapability('b/1', 'articles.create', null);
		await grantBotCapability('b1', 'articles.create', 'Welcome');
		await revokeBotCapability('b1', 'articles.edit', null);
		await revokeBotCapability('b1', 'articles.edit', 'Misused');
		expect(sent).toEqual([
			{ method: 'PUT', path: '/api/v1/bots/b%2F1/grants/articles.create', body: undefined },
			{
				method: 'PUT',
				path: '/api/v1/bots/b1/grants/articles.create',
				body: JSON.stringify({ note: 'Welcome' })
			},
			{ method: 'DELETE', path: '/api/v1/bots/b1/grants/articles.edit', body: undefined },
			{
				method: 'DELETE',
				path: '/api/v1/bots/b1/grants/articles.edit',
				body: JSON.stringify({ note: 'Misused' })
			}
		]);
	});
});

describe('readBotSourceLink', () => {
	it('links only https addresses without credentials', () => {
		expect(readBotSourceLink('https://example.org/bot')).toBe('https://example.org/bot');
		expect(readBotSourceLink('http://example.org/bot')).toBeNull();
		expect(readBotSourceLink('https://user@example.org/bot')).toBeNull();
		expect(readBotSourceLink('https://user:secret@example.org/bot')).toBeNull();
		expect(readBotSourceLink('javascript:alert(1)')).toBeNull();
		expect(readBotSourceLink(null)).toBeNull();
	});
});

describe('readModerationText', () => {
	it('trims, requires text where needed and enforces the limits', () => {
		expect(readModerationText('  ', false)).toEqual({ ok: true, text: null });
		expect(readModerationText('  ', true).ok).toBe(false);
		expect(readModerationText(' Spam \r\n', true)).toEqual({ ok: true, text: 'Spam' });
		expect(readModerationText('x'.repeat(501), true).ok).toBe(false);
		expect(readModerationText(Array(11).fill('a').join('\n'), true).ok).toBe(false);
		expect(readModerationText('😀'.repeat(500), true).ok).toBe(true);
	});
});
