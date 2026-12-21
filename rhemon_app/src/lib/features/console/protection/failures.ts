// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import { describeSettingsFailure } from '#lib/features/account-settings/failures.ts';
import { m } from '#lib/paraglide/messages.js';

const NOT_FOUND_STATUS = 404;

export function isNotFound(failure: ApiFailure): boolean {
	return failure.kind === 'error' && failure.status === NOT_FOUND_STATUS;
}

export function describeProtectionFailure(failure: ApiFailure): string {
	if (failure.kind === 'error' && failure.code === 'permission_denied') {
		return m.console_protection_denied();
	}
	return isNotFound(failure) ? m.console_protection_not_found() : describeSettingsFailure(failure);
}
