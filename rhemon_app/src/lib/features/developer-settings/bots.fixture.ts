// SPDX-License-Identifier: AGPL-3.0-only

export const BOT_ID = '0198f2d0-0000-7000-8000-000000000701';
export const TOKEN_ID = '0198f2d0-0000-7000-8000-000000000702';
export const SECOND_TOKEN_ID = '0198f2d0-0000-7000-8000-000000000703';
export const REQUEST_ID = '0198f2d0-0000-7000-8000-000000000704';
export const TOKEN_SECRET = `rbt_${'a1'.repeat(32)}0badc0de`;
export const RULES_VERSION = '2027-01-15';

export function createBotJson(changes: Record<string, unknown> = {}): Record<string, unknown> {
	return {
		id: BOT_ID,
		username: 'typo_fixbot',
		owner: { id: '0198f2d0-0000-7000-8000-000000000030', username: 'ada' },
		description: 'Fixes common typos.',
		source_url: null,
		state: 'active',
		paused_at: null,
		disabled: null,
		retired_at: null,
		capabilities: [],
		ended_capabilities: [],
		open_requests: [],
		last_decisions: [],
		active_tokens: 0,
		last_used_at: null,
		rules_version: RULES_VERSION,
		rules_accepted: true,
		created_at: '2026-12-20T10:00:00Z',
		version: 1,
		...changes
	};
}

export function createTokenJson(changes: Record<string, unknown> = {}): Record<string, unknown> {
	return {
		id: TOKEN_ID,
		name: 'Nightly run',
		scopes: [],
		state: 'active',
		last_four: 'c0de',
		created_at: '2026-12-21T09:00:00Z',
		expires_at: '2027-03-21T09:00:00Z',
		last_used_at: null,
		revoked_at: null,
		revocation_reason: null,
		...changes
	};
}
