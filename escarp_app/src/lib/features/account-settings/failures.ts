// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import { describeGeneralFailure, describeRetryDelay } from '#lib/features/auth/failures.ts';

export function describeSettingsFailure(failure: ApiFailure): string {
	if (failure.kind === 'error') {
		switch (failure.code) {
			case 'unauthenticated':
				return 'Your session has ended. Sign in again to continue.';
			case 'csrf_token_invalid':
				return 'Your session could not be confirmed. Reload the page and try again.';
			case 'rate_limited':
				return `Too many changes in a short time. Try again ${describeRetryDelay(failure.retryAfterSeconds)}.`;
		}
	}
	return describeGeneralFailure(failure);
}

export function isFailureCode(failure: ApiFailure, code: string): boolean {
	return failure.kind === 'error' && failure.code === code;
}
