// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';

const REQUEST_TIMEOUT_STATUS = 408;
const GATEWAY_TIMEOUT_STATUS = 504;
const FIRST_SERVER_ERROR = 500;
const UNREADABLE_RESPONSE_CODES: ReadonlySet<string> = new Set(['unexpected_response', 'unknown']);

export function describeUnreachable(): string {
	return typeof navigator !== 'undefined' && navigator.onLine === false
		? 'You are offline. Reconnect to the internet and try again.'
		: 'Rhemon could not be reached. Check your connection and try again.';
}

export function describeConnectionProblem(
	failure: Extract<ApiFailure, { kind: 'error' }>
): string | undefined {
	const { status, code } = failure;
	if (status === REQUEST_TIMEOUT_STATUS || status === GATEWAY_TIMEOUT_STATUS) {
		return 'Rhemon took too long to answer. Try again in a moment.';
	}
	if (status >= FIRST_SERVER_ERROR) {
		return 'Rhemon has a problem on its side and could not finish this. Try again later.';
	}
	if (UNREADABLE_RESPONSE_CODES.has(code)) {
		return 'Rhemon sent an answer that Studio cannot read. Reload the page or try again later.';
	}
	return undefined;
}
