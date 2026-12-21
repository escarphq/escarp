// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';

export const ACCOUNT_CHANGED: ApiFailure = {
	kind: 'error',
	status: 409,
	code: 'account_changed',
	retryAfterSeconds: null
};

export const SIGNED_OUT: ApiFailure = {
	kind: 'error',
	status: 401,
	code: 'unauthenticated',
	retryAfterSeconds: null
};

const UNSUPPORTED_CODES: ReadonlySet<string> = new Set([
	'unsupported_schema_version',
	'unsupported_document'
]);
const TEMPORARY_CODES: ReadonlySet<string> = new Set([
	'rate_limited',
	'request_timeout',
	'service_busy',
	'too_many_concurrent_requests'
]);
const FIRST_SERVER_ERROR = 500;

export function hasCode(failure: ApiFailure, code: string): boolean {
	return failure.kind === 'error' && failure.code === code;
}

export function hasStatus(failure: ApiFailure, status: number): boolean {
	return failure.kind === 'error' && failure.status === status;
}

export function isUnsupported(failure: ApiFailure): boolean {
	return failure.kind === 'error' && UNSUPPORTED_CODES.has(failure.code);
}

export function isTemporary(failure: ApiFailure): boolean {
	return failure.kind === 'error' && TEMPORARY_CODES.has(failure.code);
}

export function hasUncertainOutcome(failure: ApiFailure): boolean {
	if (failure.kind === 'unreachable') return true;
	if (isTemporary(failure)) return false;
	return failure.status < 400 || failure.status >= FIRST_SERVER_ERROR;
}

export function isRedactionRejection(failure: ApiFailure): boolean {
	return (
		hasCode(failure, 'redacted_content') ||
		(hasCode(failure, 'draft_conflict') && readDetail(failure, 'reason') === 'redaction')
	);
}

export function readDetail(failure: ApiFailure, name: string): string | undefined {
	const value = failure.kind === 'error' ? failure.details?.[name] : undefined;
	return typeof value === 'string' ? value : undefined;
}
