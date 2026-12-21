// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import { describeSettingsFailure } from '#lib/features/account-settings/failures.ts';
import { m } from '#lib/paraglide/messages.js';

export function describeAuditFailure(failure: ApiFailure, filtered: boolean): string {
	if (filtered && failure.kind === 'error' && failure.code === 'invalid_query') {
		return m.console_audit_invalid_filter();
	}
	return describeRecordFailure(failure);
}

export function describeRecordFailure(failure: ApiFailure): string {
	if (failure.kind === 'error') {
		if (failure.code === 'permission_denied') return m.console_denied_text();
		if (failure.code === 'invalid_query') return m.console_record_invalid_query();
	}
	return describeSettingsFailure(failure);
}
