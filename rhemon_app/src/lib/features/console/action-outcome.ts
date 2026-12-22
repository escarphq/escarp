// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';

export type ActionOutcome =
	{ kind: 'done' } | { kind: 'invalid' } | { kind: 'failed'; message: string; stale: boolean };

export const NOT_FOUND_STATUS = 404;
const CONFLICT_STATUS = 409;

export const ACTION_DONE: ActionOutcome = { kind: 'done' };
export const ACTION_INVALID: ActionOutcome = { kind: 'invalid' };

export function isStaleState(failure: ApiFailure): boolean {
	return (
		failure.kind === 'error' &&
		(failure.status === NOT_FOUND_STATUS || failure.status === CONFLICT_STATUS)
	);
}

export function failAction(failure: ApiFailure, message: string): ActionOutcome {
	return { kind: 'failed', message, stale: isStaleState(failure) };
}
