// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import { m } from '#lib/paraglide/messages.js';

const SECONDS_PER_MINUTE = 60;
const SECONDS_PER_HOUR = 3600;

export function describeRetryDelay(seconds: number | null): string {
	if (seconds === null || seconds < 1) return m.error_retry_moment();
	if (seconds < SECONDS_PER_MINUTE) return m.error_retry_seconds({ count: seconds });
	if (seconds > SECONDS_PER_HOUR) {
		return m.error_retry_hours({ count: Math.ceil(seconds / SECONDS_PER_HOUR) });
	}
	return m.error_retry_minutes({ count: Math.ceil(seconds / SECONDS_PER_MINUTE) });
}

export function describeGeneralFailure(failure: ApiFailure): string {
	if (failure.kind === 'unreachable') return m.error_unreachable();
	switch (failure.code) {
		case 'rate_limited':
			return m.error_rate_limited({ delay: describeRetryDelay(failure.retryAfterSeconds) });
		case 'service_busy':
			return m.error_service_busy({ delay: describeRetryDelay(failure.retryAfterSeconds) });
		default:
			return m.error_unexpected();
	}
}
