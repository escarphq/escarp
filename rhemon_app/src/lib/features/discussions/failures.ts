// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import { describeSettingsFailure } from '#lib/features/account-settings/failures.ts';
import { formatRevisionTimestamp } from '#lib/features/articles/format.ts';
import { describeRetryDelay } from '#lib/features/auth/failures.ts';
import { m } from '#lib/paraglide/messages.js';
import {
	MAX_COMMENT_BLOCKS,
	MAX_COMMENT_CHARACTERS,
	MAX_COMMENT_ITEMS,
	type BodyProblem
} from './body.ts';

const HTTP_FORBIDDEN = 403;

export type CommentFailure =
	| { kind: 'message'; message: string }
	| { kind: 'session-ended'; message: string }
	| { kind: 'parent-deleted'; message: string }
	| { kind: 'missing'; message: string }
	| { kind: 'conflict'; message: string; currentVersion: number | null };

export type CommentOutcome<T> = { ok: true; value: T } | { ok: false; failure: CommentFailure };

function readCurrentVersion(details: Readonly<Record<string, unknown>> | undefined): number | null {
	const version = details?.current_version;
	return typeof version === 'number' && Number.isInteger(version) && version >= 0 ? version : null;
}

function describeRestriction(details: Readonly<Record<string, unknown>> | undefined): string {
	const reason = typeof details?.reason === 'string' ? details.reason.trim() : '';
	const expiresAt = typeof details?.expires_at === 'string' ? details.expires_at : null;
	const shownReason = reason === '' ? m.discussion_error_restricted_no_reason() : reason;
	if (expiresAt === null || Number.isNaN(Date.parse(expiresAt))) {
		return m.discussion_error_restricted_open({ reason: shownReason });
	}
	return m.discussion_error_restricted_until({
		reason: shownReason,
		date: formatRevisionTimestamp(expiresAt)
	});
}

export function describeCommentFailure(failure: ApiFailure): CommentFailure {
	if (failure.kind === 'error') {
		switch (failure.code) {
			case 'unauthenticated':
				return { kind: 'session-ended', message: m.settings_session_ended() };
			case 'comment_conflict':
				return {
					kind: 'conflict',
					message: m.discussion_error_conflict(),
					currentVersion: readCurrentVersion(failure.details)
				};
			case 'parent_deleted':
				return { kind: 'parent-deleted', message: m.discussion_error_parent_deleted() };
			case 'comment_deleted':
				return { kind: 'missing', message: m.discussion_error_missing() };
			case 'comment_erased':
				return { kind: 'message', message: m.discussion_error_erased() };
			case 'invalid_parent':
				return { kind: 'message', message: m.discussion_error_parent_invalid() };
			case 'invalid_comment':
				return { kind: 'message', message: m.discussion_error_invalid() };
			case 'account_restricted':
				return { kind: 'message', message: describeRestriction(failure.details) };
			case 'redaction_register_unavailable':
				return { kind: 'message', message: m.discussion_error_register_unavailable() };
			case 'comment_limit_exceeded':
				return {
					kind: 'message',
					message: m.discussion_error_limit({
						delay: describeRetryDelay(failure.retryAfterSeconds)
					})
				};
		}
		if (failure.status === 404) return { kind: 'missing', message: m.discussion_error_missing() };
		if (failure.status === HTTP_FORBIDDEN && failure.code !== 'csrf_token_invalid') {
			return { kind: 'message', message: m.discussion_error_forbidden() };
		}
	}
	return { kind: 'message', message: describeSettingsFailure(failure) };
}

export function describeBodyProblem(problem: BodyProblem): string {
	switch (problem) {
		case 'empty':
			return m.discussion_problem_empty();
		case 'too_long':
			return m.discussion_problem_too_long({ max: MAX_COMMENT_CHARACTERS });
		case 'too_many_blocks':
			return m.discussion_problem_blocks({ max: MAX_COMMENT_BLOCKS });
		case 'too_many_items':
			return m.discussion_problem_items({ max: MAX_COMMENT_ITEMS });
		case 'too_many_runs':
			return m.discussion_problem_runs();
	}
}
