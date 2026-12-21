// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import { describeSettingsFailure } from '#lib/features/account-settings/failures.ts';
import { m } from '#lib/paraglide/messages.js';

export interface RestrictionFailure {
	message: string;
	stale: boolean;
}

const NOT_FOUND_STATUS = 404;

export function describeRestrictionFailure(failure: ApiFailure): RestrictionFailure {
	if (failure.kind === 'error') {
		switch (failure.code) {
			case 'permission_denied':
				return { message: m.console_restriction_denied(), stale: false };
			case 'cannot_restrict_self':
				return { message: m.console_restriction_self(), stale: false };
			case 'last_administrator':
				return { message: m.console_restriction_last_administrator(), stale: false };
			case 'already_restricted':
				return { message: m.console_restriction_already_active(), stale: true };
			case 'restriction_ended':
				return { message: m.console_restriction_already_ended(), stale: true };
		}
		if (failure.status === NOT_FOUND_STATUS) {
			return { message: m.console_restriction_not_found(), stale: true };
		}
	}
	return { message: describeSettingsFailure(failure), stale: false };
}
