// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import type { ApiFailure } from '#lib/api/client.ts';

const REQUEST_TIMEOUT_STATUS = 408;
const GATEWAY_TIMEOUT_STATUS = 504;
const FIRST_SERVER_ERROR = 500;
const UNREADABLE_RESPONSE_CODES: ReadonlySet<string> = new Set(['unexpected_response', 'unknown']);

export function describeUnreachable(): string {
	return typeof navigator !== 'undefined' && navigator.onLine === false
		? m.studio_connection_offline()
		: m.studio_connection_unreachable();
}

export function describeConnectionProblem(
	failure: Extract<ApiFailure, { kind: 'error' }>
): string | undefined {
	const { status, code } = failure;
	if (status === REQUEST_TIMEOUT_STATUS || status === GATEWAY_TIMEOUT_STATUS) {
		return m.studio_connection_timeout();
	}
	if (status >= FIRST_SERVER_ERROR) {
		return m.studio_connection_server_error();
	}
	if (UNREADABLE_RESPONSE_CODES.has(code)) {
		return m.studio_connection_unreadable();
	}
	return undefined;
}
