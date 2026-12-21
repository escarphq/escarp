// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import { describeSettingsFailure } from '#lib/features/account-settings/failures.ts';
import { m } from '#lib/paraglide/messages.js';

export type ReportActionField = 'note' | 'urgency' | 'decision' | 'assignee' | 'affected';

export interface ReportActionFailure {
	message: string;
	field: ReportActionField | null;
	reload: boolean;
}

export interface ReportLoadFailure {
	kind: 'forbidden' | 'not-found' | 'unavailable' | 'failed';
	message: string;
}

const FIELD_BY_API_FIELD: Record<string, ReportActionField> = {
	note: 'note',
	urgency: 'urgency',
	decision: 'decision',
	assigned_to: 'assignee',
	affected: 'affected'
};

export function describeLoadFailure(failure: ApiFailure): ReportLoadFailure {
	if (failure.kind === 'error') {
		if (failure.code === 'permission_denied')
			return { kind: 'forbidden', message: m.console_denied_text() };
		if (failure.code === 'not_found')
			return { kind: 'not-found', message: m.console_reports_failure_not_found() };
		if (failure.code === 'reports_unavailable') {
			return { kind: 'unavailable', message: m.console_reports_unavailable() };
		}
		if (failure.code === 'invalid_query') {
			return { kind: 'failed', message: m.console_reports_query_rejected() };
		}
	}
	return { kind: 'failed', message: describeSettingsFailure(failure) };
}

export function describeActionFailure(failure: ApiFailure): ReportActionFailure {
	if (failure.kind === 'error') {
		switch (failure.code) {
			case 'invalid_case_transition':
				return { message: m.console_reports_failure_transition(), field: null, reload: true };
			case 'case_file_deleted':
				return {
					message: m.console_reports_failure_case_file_deleted(),
					field: null,
					reload: true
				};
			case 'invalid_assignee':
				return { message: m.console_reports_failure_assignee(), field: 'assignee', reload: false };
			case 'invalid_case_event': {
				const apiField = failure.details?.field;
				const field = typeof apiField === 'string' ? (FIELD_BY_API_FIELD[apiField] ?? null) : null;
				return { message: m.console_reports_failure_rejected(), field, reload: false };
			}
			case 'permission_denied':
				return { message: m.console_reports_failure_permission(), field: null, reload: false };
			case 'not_found':
				return { message: m.console_reports_failure_not_found(), field: null, reload: false };
			case 'reports_unavailable':
				return { message: m.console_reports_unavailable(), field: null, reload: false };
		}
	}
	return { message: describeSettingsFailure(failure), field: null, reload: false };
}
