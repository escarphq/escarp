// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import { describeGeneralFailure, describeRetryDelay } from '#lib/features/auth/failures.ts';
import { describeProtection } from '#lib/features/protection/failures.ts';
import { describeRestriction } from '#lib/features/restrictions/failures.ts';
import { m } from '#lib/paraglide/messages.js';

export function describeSettingsFailure(failure: ApiFailure): string {
	if (failure.kind === 'error') {
		switch (failure.code) {
			case 'unauthenticated':
				return m.settings_session_ended();
			case 'csrf_token_invalid':
				return m.settings_session_unconfirmed();
			case 'rate_limited':
				return m.settings_rate_limited({ delay: describeRetryDelay(failure.retryAfterSeconds) });
		}
	}
	return (
		describeRestriction(failure) ?? describeProtection(failure) ?? describeGeneralFailure(failure)
	);
}

export function isFailureCode(failure: ApiFailure, code: string): boolean {
	return failure.kind === 'error' && failure.code === code;
}
