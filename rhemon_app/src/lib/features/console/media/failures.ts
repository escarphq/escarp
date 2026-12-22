// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import { describeSettingsFailure } from '#lib/features/account-settings/failures.ts';
import { m } from '#lib/paraglide/messages.js';
import { NOT_FOUND_STATUS } from '../action-outcome.ts';

export function describeMediaFailure(failure: ApiFailure): string {
	if (failure.kind === 'error') {
		switch (failure.code) {
			case 'permission_denied':
				return m.console_media_denied();
			case 'invalid_case_reference':
				return m.console_redaction_case_invalid();
			case 'redaction_register_unavailable':
				return m.console_media_register_unavailable();
		}
		if (failure.status === NOT_FOUND_STATUS) return m.console_media_missing();
	}
	return describeSettingsFailure(failure);
}
