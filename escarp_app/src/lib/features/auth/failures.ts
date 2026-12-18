// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';

const SECONDS_PER_MINUTE = 60;

export const UNREACHABLE_MESSAGE =
	'Escarp could not be reached. Check your connection and try again.';
export const UNEXPECTED_MESSAGE = 'Something went wrong on our side. Try again in a moment.';

export function describeRetryDelay(seconds: number | null): string {
	if (seconds === null || seconds < 1) return 'in a moment';
	if (seconds < SECONDS_PER_MINUTE) return seconds === 1 ? 'in 1 second' : `in ${seconds} seconds`;
	const minutes = Math.ceil(seconds / SECONDS_PER_MINUTE);
	return minutes === 1 ? 'in 1 minute' : `in ${minutes} minutes`;
}

export function describeGeneralFailure(failure: ApiFailure): string {
	if (failure.kind === 'unreachable') return UNREACHABLE_MESSAGE;
	switch (failure.code) {
		case 'rate_limited':
			return `Too many attempts from your network. Try again ${describeRetryDelay(failure.retryAfterSeconds)}.`;
		case 'service_busy':
			return `Escarp is handling a lot of requests right now. Try again ${describeRetryDelay(failure.retryAfterSeconds)}.`;
		default:
			return UNEXPECTED_MESSAGE;
	}
}
