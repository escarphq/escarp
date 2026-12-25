// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import { describeSettingsFailure } from '#lib/features/account-settings/failures.ts';
import { m } from '#lib/paraglide/messages.js';
import { NOT_FOUND_STATUS } from '../action-outcome.ts';

export function describeBotFailure(failure: ApiFailure): string {
	if (failure.kind === 'error') {
		switch (failure.code) {
			case 'permission_denied':
				return m.console_bots_denied();
			case 'cannot_grant_own_bot':
				return m.console_bots_own_grant();
			case 'cannot_enable_own_bot':
				return m.console_bots_own_enable();
			case 'bot_retired':
				return m.console_bots_retired_already();
			case 'bot_rules_outdated':
				return m.console_bots_rules_pending();
			case 'request_closed':
				return m.console_bots_request_closed();
			case 'invalid_note':
			case 'invalid_reason':
				return m.console_bots_text_invalid();
		}
		if (failure.status === NOT_FOUND_STATUS) return m.console_bots_missing();
	}
	return describeSettingsFailure(failure);
}

export function isRejectedText(failure: ApiFailure): boolean {
	return (
		failure.kind === 'error' &&
		(failure.code === 'invalid_note' || failure.code === 'invalid_reason')
	);
}
