// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import { describeSettingsFailure } from '#lib/features/account-settings/failures.ts';
import { describeRetryDelay } from '#lib/features/auth/failures.ts';
import { m } from '#lib/paraglide/messages.js';

export type NextStep = 'retry' | 'check' | 'content' | 'reason';

export interface RedactionProblem {
	message: string;
	next: NextStep;
}

const HTTP_SERVER_ERROR = 500;
const REJECTED_BEFORE_WORK: ReadonlySet<string> = new Set([
	'service_busy',
	'redaction_register_unavailable'
]);
const STALE_CHECK_CODES: ReadonlySet<string> = new Set([
	'redaction_changed',
	'redaction_id_conflict',
	'confirmation_required'
]);

export function describeRedactionFailure(failure: ApiFailure): RedactionProblem {
	if (failure.kind === 'unreachable') return { message: m.error_unreachable(), next: 'retry' };
	switch (failure.code) {
		case 'redaction_changed':
			return { message: m.console_redaction_problem_changed(), next: 'check' };
		case 'redaction_id_conflict':
			return { message: m.console_redaction_problem_id_conflict(), next: 'check' };
		case 'confirmation_required':
			return { message: m.console_redaction_problem_confirmation(), next: 'check' };
		case 'redaction_requires_edit':
			return { message: m.console_redaction_problem_requires_edit(), next: 'content' };
		case 'redaction_target_not_found':
			return { message: m.console_redaction_problem_target_not_found(), next: 'content' };
		case 'redaction_too_large':
			return { message: m.console_redaction_problem_too_large(), next: 'content' };
		case 'invalid_redaction':
			return { message: m.console_redaction_problem_invalid(), next: 'content' };
		case 'not_found':
			return { message: m.console_redaction_problem_not_found(), next: 'content' };
		case 'unsupported_document':
			return { message: m.console_redaction_problem_unsupported(), next: 'content' };
		case 'redaction_register_unavailable':
			return { message: m.console_redaction_problem_register(), next: 'retry' };
		case 'service_busy':
			return {
				message: m.console_redaction_problem_busy({
					delay: describeRetryDelay(failure.retryAfterSeconds)
				}),
				next: 'retry'
			};
		case 'permission_denied':
			return { message: m.console_redaction_problem_permission(), next: 'content' };
		case 'unauthenticated':
		case 'csrf_token_invalid':
			return { message: m.console_redaction_problem_session(), next: 'retry' };
		default:
			return { message: describeSettingsFailure(failure), next: 'retry' };
	}
}

export function describeCaseCheckFailure(failure: ApiFailure): string {
	if (failure.kind === 'unreachable') return m.console_redaction_case_check_unreachable();
	switch (failure.code) {
		case 'not_found':
			return m.console_redaction_case_check_not_found();
		case 'service_busy':
			return m.console_redaction_case_check_busy({
				delay: describeRetryDelay(failure.retryAfterSeconds)
			});
		case 'permission_denied':
			return m.console_redaction_case_check_permission();
		default:
			return describeSettingsFailure(failure);
	}
}

export function needsFreshCheck(failure: ApiFailure): boolean {
	return failure.kind === 'error' && STALE_CHECK_CODES.has(failure.code);
}

export function isIdConflict(failure: ApiFailure): boolean {
	return failure.kind === 'error' && failure.code === 'redaction_id_conflict';
}

export function isExecutionUncertain(failure: ApiFailure): boolean {
	if (failure.kind === 'unreachable') return true;
	return failure.status >= HTTP_SERVER_ERROR && !REJECTED_BEFORE_WORK.has(failure.code);
}
