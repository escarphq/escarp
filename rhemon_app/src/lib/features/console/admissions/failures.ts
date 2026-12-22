// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import { describeSettingsFailure } from '#lib/features/account-settings/failures.ts';
import { m } from '#lib/paraglide/messages.js';

const NOT_FOUND_STATUS = 404;

export function describeAdmissionFailure(failure: ApiFailure): string {
	if (failure.kind === 'error') {
		switch (failure.code) {
			case 'permission_denied':
				return m.console_admissions_denied();
			case 'account_not_eligible':
				return m.console_admissions_not_eligible();
			case 'cannot_withdraw_own_admission':
				return m.console_admissions_own();
			case 'last_administrator':
				return m.console_admissions_last_administrator();
		}
		if (failure.status === NOT_FOUND_STATUS) return m.console_admissions_not_found();
	}
	return describeSettingsFailure(failure);
}
