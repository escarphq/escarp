// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import type { ReportActionKind } from './actions.ts';
import {
	MAX_AFFECTED_PER_KIND,
	MAX_NOTE_CHARACTERS,
	MAX_NOTE_LINES,
	type ReportActionProblem
} from './action-request.ts';

export interface ReportActionText {
	title: () => string;
	description: () => string;
	submit: () => string;
	recorded: () => string;
	confirmTitle?: () => string;
	confirmText?: () => string;
	confirmSubmit?: () => string;
}

export const REPORT_ACTION_TEXT: Record<ReportActionKind, ReportActionText> = {
	acknowledged: {
		title: m.console_reports_action_acknowledged_title,
		description: m.console_reports_action_acknowledged_description,
		submit: m.console_reports_action_acknowledged_submit,
		recorded: m.console_reports_action_acknowledged_recorded
	},
	assessment: {
		title: m.console_reports_action_assessment_title,
		description: m.console_reports_action_assessment_description,
		submit: m.console_reports_action_assessment_submit,
		recorded: m.console_reports_action_assessment_recorded
	},
	decided: {
		title: m.console_reports_action_decided_title,
		description: m.console_reports_action_decided_description,
		submit: m.console_reports_action_decided_submit,
		recorded: m.console_reports_action_decided_recorded,
		confirmTitle: m.console_reports_confirm_decided_title,
		confirmText: m.console_reports_confirm_decided_text,
		confirmSubmit: m.console_reports_confirm_decided_submit
	},
	reporter_informed: {
		title: m.console_reports_action_reporter_informed_title,
		description: m.console_reports_action_reporter_informed_description,
		submit: m.console_reports_action_reporter_informed_submit,
		recorded: m.console_reports_action_reporter_informed_recorded
	},
	authors_informed: {
		title: m.console_reports_action_authors_informed_title,
		description: m.console_reports_action_authors_informed_description,
		submit: m.console_reports_action_authors_informed_submit,
		recorded: m.console_reports_action_authors_informed_recorded
	},
	assigned: {
		title: m.console_reports_action_assigned_title,
		description: m.console_reports_action_assigned_description,
		submit: m.console_reports_action_assigned_submit,
		recorded: m.console_reports_action_assigned_recorded
	},
	urgency_set: {
		title: m.console_reports_action_urgency_set_title,
		description: m.console_reports_action_urgency_set_description,
		submit: m.console_reports_action_urgency_set_submit,
		recorded: m.console_reports_action_urgency_set_recorded
	},
	note: {
		title: m.console_reports_action_note_title,
		description: m.console_reports_action_note_description,
		submit: m.console_reports_action_note_submit,
		recorded: m.console_reports_action_note_recorded
	},
	closed: {
		title: m.console_reports_action_closed_title,
		description: m.console_reports_action_closed_description,
		submit: m.console_reports_action_closed_submit,
		recorded: m.console_reports_action_closed_recorded,
		confirmTitle: m.console_reports_confirm_closed_title,
		confirmText: m.console_reports_confirm_closed_text,
		confirmSubmit: m.console_reports_confirm_closed_submit
	},
	reopened: {
		title: m.console_reports_action_reopened_title,
		description: m.console_reports_action_reopened_description,
		submit: m.console_reports_action_reopened_submit,
		recorded: m.console_reports_action_reopened_recorded,
		confirmTitle: m.console_reports_confirm_reopened_title,
		confirmText: m.console_reports_confirm_reopened_text,
		confirmSubmit: m.console_reports_confirm_reopened_submit
	}
};

const PROBLEM_TEXT: Record<ReportActionProblem, () => string> = {
	note_missing: m.console_reports_problem_note_missing,
	note_too_long: () => m.console_reports_problem_note_too_long({ max: MAX_NOTE_CHARACTERS }),
	note_too_many_lines: () => m.console_reports_problem_note_too_many_lines({ max: MAX_NOTE_LINES }),
	urgency_missing: m.console_reports_problem_urgency_missing,
	decision_missing: m.console_reports_problem_decision_missing,
	assignee_missing: m.console_reports_problem_assignee_missing,
	assignee_invalid: m.console_reports_problem_assignee_invalid,
	affected_invalid: m.console_reports_problem_affected_invalid,
	affected_too_many: () =>
		m.console_reports_problem_affected_too_many({ max: MAX_AFFECTED_PER_KIND })
};

export const describeActionProblem = (problem: ReportActionProblem) => PROBLEM_TEXT[problem]();
