// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import { describeSettingsFailure } from '#lib/features/account-settings/failures.ts';
import { m } from '#lib/paraglide/messages.js';

export function describeAccessSettingsFailure(failure: ApiFailure): string {
	if (failure.kind === 'error') {
		switch (failure.code) {
			case 'permission_denied':
				return m.console_access_denied();
			case 'own_admission_missing':
				return m.console_access_own_admission_missing();
			case 'last_administrator':
				return m.console_access_last_administrator();
		}
	}
	return describeSettingsFailure(failure);
}
