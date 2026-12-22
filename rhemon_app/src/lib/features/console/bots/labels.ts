// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import type { BotState } from './api.ts';

const STATE_LABELS: Record<BotState, () => string> = {
	active: m.console_bots_state_active,
	paused: m.console_bots_state_paused,
	disabled: m.console_bots_state_disabled,
	retired: m.console_bots_state_retired
};

const CAPABILITY_LABELS: ReadonlyMap<string, () => string> = new Map([
	['articles.create', m.console_bots_capability_articles_create],
	['articles.edit', m.console_bots_capability_articles_edit]
]);

const DECISION_LABELS: ReadonlyMap<string, () => string> = new Map([
	['granted', m.console_bots_decision_granted],
	['declined', m.console_bots_decision_declined],
	['withdrawn', m.console_bots_decision_withdrawn]
]);

export function describeBotState(state: BotState): string {
	return STATE_LABELS[state]();
}

export function describeCapability(capability: string): string {
	return CAPABILITY_LABELS.get(capability)?.() ?? capability;
}

export function describeDecision(decision: string): string {
	return DECISION_LABELS.get(decision)?.() ?? decision;
}
