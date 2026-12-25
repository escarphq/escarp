// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import { describeRetryDelay } from '#lib/features/auth/failures.ts';
import { describeSettingsFailure } from '#lib/features/account-settings/failures.ts';
import { m } from '#lib/paraglide/messages.js';

export type BotField = 'username' | 'description' | 'sourceUrl' | 'rules';
export type TokenField = 'name' | 'currentPassword';

interface DescribedFailure<Field extends string> {
	field?: Field;
	message: string;
}

export function describeBotFailure(failure: ApiFailure): string {
	if (failure.kind === 'error') {
		switch (failure.code) {
			case 'not_found':
				return m.settings_developer_bot_missing();
			case 'bot_retired':
				return m.settings_developer_bot_retired_failure();
			case 'bot_disabled':
				return m.settings_developer_bot_disabled_failure();
			case 'request_pending':
				return m.settings_developer_request_pending();
			case 'capability_granted':
				return m.settings_developer_request_granted_already();
			case 'bot_rules_outdated':
				return m.settings_developer_rules_outdated();
			case 'invalid_capability':
			case 'invalid_scope':
			case 'invalid_expiry':
				return m.settings_developer_reload_and_retry();
		}
	}
	return describeSettingsFailure(failure);
}

export function isOutdatedBotFailure(failure: ApiFailure): boolean {
	return (
		failure.kind === 'error' &&
		(failure.code === 'not_found' ||
			failure.code === 'bot_retired' ||
			failure.code === 'bot_disabled' ||
			failure.code === 'bot_rules_outdated')
	);
}

export function describeBotCreationFailure(failure: ApiFailure): DescribedFailure<BotField> {
	if (failure.kind === 'error') {
		switch (failure.code) {
			case 'invalid_username':
				return { field: 'username', message: m.settings_developer_username_invalid() };
			case 'username_reserved':
				return { field: 'username', message: m.auth_username_reserved() };
			case 'username_taken':
				return { field: 'username', message: m.auth_username_taken() };
			case 'rules_not_accepted':
				return { field: 'rules', message: m.settings_developer_rules_missing() };
			case 'invalid_bot':
				return { message: m.settings_developer_details_invalid() };
			case 'bot_limit_reached':
				return { message: m.settings_developer_bot_limit() };
			case 'creation_limit_reached':
				return {
					message: m.settings_developer_bot_creation_limit({
						delay: describeRetryDelay(failure.retryAfterSeconds)
					})
				};
		}
	}
	return { message: describeBotFailure(failure) };
}

export function describeTokenCreationFailure(failure: ApiFailure): DescribedFailure<TokenField> {
	if (failure.kind === 'error') {
		switch (failure.code) {
			case 'incorrect_password':
				return {
					field: 'currentPassword',
					message: m.settings_security_current_incorrect()
				};
			case 'invalid_bot':
				return { field: 'name', message: m.settings_developer_token_name_invalid() };
			case 'token_limit_reached':
				return { message: m.settings_developer_token_limit() };
			case 'creation_limit_reached':
				return {
					message: m.settings_developer_token_creation_limit({
						delay: describeRetryDelay(failure.retryAfterSeconds)
					})
				};
			case 'rate_limited':
				return {
					message: m.settings_developer_password_rate_limited({
						delay: describeRetryDelay(failure.retryAfterSeconds)
					})
				};
			case 'password_changed':
				return { message: m.settings_developer_password_changed() };
		}
	}
	return { message: describeBotFailure(failure) };
}
