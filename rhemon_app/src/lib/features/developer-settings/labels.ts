// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import type {
	BotCapability,
	BotState,
	RequestDecision,
	TokenLifetime,
	TokenRevocationReason,
	TokenState
} from './api.ts';

export function describeBotState(state: BotState): string {
	switch (state) {
		case 'active':
			return m.settings_developer_state_active();
		case 'paused':
			return m.settings_developer_state_paused();
		case 'disabled':
			return m.settings_developer_state_disabled();
		case 'retired':
			return m.settings_developer_state_retired();
	}
}

export function describeCapability(capability: BotCapability): string {
	switch (capability) {
		case 'articles.create':
			return m.settings_developer_capability_create();
		case 'articles.edit':
			return m.settings_developer_capability_edit();
	}
}

export function describeCapabilityPurpose(capability: BotCapability): string {
	switch (capability) {
		case 'articles.create':
			return m.settings_developer_capability_create_purpose();
		case 'articles.edit':
			return m.settings_developer_capability_edit_purpose();
	}
}

export function describeDecision(decision: RequestDecision): string {
	switch (decision) {
		case 'granted':
			return m.settings_developer_decision_granted();
		case 'declined':
			return m.settings_developer_decision_declined();
		case 'withdrawn':
			return m.settings_developer_decision_withdrawn();
	}
}

export function describeTokenState(state: TokenState): string {
	switch (state) {
		case 'active':
			return m.settings_developer_token_state_active();
		case 'expired':
			return m.settings_developer_token_state_expired();
		case 'revoked':
			return m.settings_developer_token_state_revoked();
	}
}

export function describeRevocationReason(reason: TokenRevocationReason): string {
	switch (reason) {
		case 'owner':
			return m.settings_developer_revoked_by_owner();
		case 'moderation':
			return m.settings_developer_revoked_by_moderation();
		case 'retired':
			return m.settings_developer_revoked_by_retirement();
		case 'password_reset':
			return m.settings_developer_revoked_by_password_reset();
		case 'password_change':
			return m.settings_developer_revoked_by_password_change();
	}
}

export function describeScopes(scopes: readonly BotCapability[]): string {
	if (scopes.length === 0) return m.settings_developer_scopes_read_only();
	return scopes.map(describeCapability).join(', ');
}

export function describeLifetime(lifetime: TokenLifetime): string {
	if (lifetime === null) return m.settings_developer_token_lifetime_none();
	return m.settings_developer_token_lifetime_days({ count: lifetime });
}
