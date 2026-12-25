// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiOutcome } from '#lib/api/client.ts';
import { m } from '#lib/paraglide/messages.js';
import {
	BOT_CAPABILITIES,
	declineBotRequest,
	disableBot,
	enableBot,
	grantBotCapability,
	retireBot,
	revokeBotCapability,
	revokeBotTokens,
	type Bot,
	type BotCapability,
	type BotRequest
} from './api.ts';
import { describeCapability } from './labels.ts';

export type BotAction =
	| { kind: 'grant'; capability: string }
	| { kind: 'revoke'; capability: string }
	| { kind: 'decline'; request: BotRequest }
	| { kind: 'disable' }
	| { kind: 'enable' }
	| { kind: 'retire' }
	| { kind: 'revoke_tokens' };

export interface BotActionText {
	title: string;
	description: string;
	confirmLabel: string;
	field: { label: string; hint: string; required: boolean } | null;
}

export interface BotActionAvailability {
	grantable: readonly BotCapability[];
	revoke: boolean;
	decline: boolean;
	grantRequests: boolean;
	disable: boolean;
	enable: boolean;
	retire: boolean;
	revokeTokens: boolean;
}

export function isOwnBot(bot: Bot, accountId: string | undefined): boolean {
	return accountId !== undefined && bot.owner.id === accountId;
}

export function listBotActions(bot: Bot, accountId: string | undefined): BotActionAvailability {
	const open = bot.state !== 'retired';
	const own = isOwnBot(bot, accountId);
	const grants = open && !own && bot.rulesAccepted;
	const held = new Set(bot.capabilities.map(({ capability }) => capability));
	return {
		grantable: grants ? BOT_CAPABILITIES.filter((capability) => !held.has(capability)) : [],
		revoke: open,
		decline: open,
		grantRequests: grants,
		disable: open && bot.disabled === null,
		enable: open && bot.disabled !== null && !own,
		retire: open,
		revokeTokens: open && bot.activeTokens > 0
	};
}

export function describeBotAction(action: BotAction, bot: Bot): BotActionText {
	const name = bot.username;
	switch (action.kind) {
		case 'grant': {
			const capability = describeCapability(action.capability);
			return {
				title: m.console_bots_grant_title({ capability, bot: name }),
				description: m.console_bots_grant_text(),
				confirmLabel: m.console_bots_grant(),
				field: {
					label: m.console_bots_note_optional(),
					hint: m.console_bots_note_hint(),
					required: false
				}
			};
		}
		case 'revoke': {
			const capability = describeCapability(action.capability);
			return {
				title: m.console_bots_revoke_title({ capability, bot: name }),
				description: m.console_bots_revoke_text(),
				confirmLabel: m.console_bots_revoke(),
				field: {
					label: m.console_bots_note_optional(),
					hint: m.console_bots_note_hint(),
					required: false
				}
			};
		}
		case 'decline':
			return {
				title: m.console_bots_decline_title({
					capability: describeCapability(action.request.capability),
					bot: name
				}),
				description: m.console_bots_decline_text(),
				confirmLabel: m.console_bots_decline(),
				field: { label: m.console_bots_note(), hint: m.console_bots_note_hint(), required: true }
			};
		case 'disable':
			return {
				title: m.console_bots_disable_title({ bot: name }),
				description: m.console_bots_disable_text(),
				confirmLabel: m.console_bots_disable(),
				field: {
					label: m.console_bots_reason(),
					hint: m.console_bots_reason_hint(),
					required: true
				}
			};
		case 'enable':
			return {
				title: m.console_bots_enable_title({ bot: name }),
				description: m.console_bots_enable_text(),
				confirmLabel: m.console_bots_enable(),
				field: null
			};
		case 'retire':
			return {
				title: m.console_bots_retire_title({ bot: name }),
				description: m.console_bots_retire_text(),
				confirmLabel: m.console_bots_retire(),
				field: null
			};
		case 'revoke_tokens':
			return {
				title: m.console_bots_tokens_title({ bot: name }),
				description: m.console_bots_tokens_text({ count: bot.activeTokens }),
				confirmLabel: m.console_bots_tokens_revoke(),
				field: null
			};
	}
}

export async function runBotAction(
	action: BotAction,
	bot: Bot,
	text: string | null
): Promise<ApiOutcome<Bot | null>> {
	switch (action.kind) {
		case 'grant':
			return grantBotCapability(bot.id, action.capability, text);
		case 'revoke':
			return revokeBotCapability(bot.id, action.capability, text);
		case 'decline':
			return declineBotRequest(bot.id, action.request.id, text ?? '');
		case 'disable':
			return disableBot(bot.id, text ?? '');
		case 'enable':
			return enableBot(bot.id);
		case 'retire':
			return retireBot(bot.id);
		case 'revoke_tokens': {
			const result = await revokeBotTokens(bot.id);
			return result.ok ? { ok: true, value: null } : result;
		}
	}
}

export function describeBotActionDone(action: BotAction, bot: Bot): string {
	switch (action.kind) {
		case 'grant':
			return m.console_bots_granted_message({
				capability: describeCapability(action.capability),
				bot: bot.username
			});
		case 'revoke':
			return m.console_bots_revoked_message({
				capability: describeCapability(action.capability),
				bot: bot.username
			});
		case 'decline':
			return m.console_bots_declined_message({ bot: bot.username });
		case 'disable':
			return m.console_bots_disabled_message({ bot: bot.username });
		case 'enable':
			return m.console_bots_enabled_message({ bot: bot.username });
		case 'retire':
			return m.console_bots_retired_message({ bot: bot.username });
		case 'revoke_tokens':
			return m.console_bots_tokens_revoked_message({ bot: bot.username });
	}
}
