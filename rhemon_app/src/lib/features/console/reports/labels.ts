// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import type {
	AffectedKind,
	ReportCategory,
	ReportDecision,
	ReportStatus,
	ReportUrgency
} from './types.ts';

const STATUS_LABELS: Record<ReportStatus, () => string> = {
	received: m.console_reports_status_received,
	acknowledged: m.console_reports_status_acknowledged,
	in_review: m.console_reports_status_in_review,
	decided: m.console_reports_status_decided,
	closed: m.console_reports_status_closed
};

const CATEGORY_LABELS: Record<ReportCategory, () => string> = {
	copyright: m.report_category_copyright,
	privacy: m.report_category_privacy,
	personality_rights: m.report_category_personality_rights,
	other: m.report_category_other
};

const URGENCY_LABELS: Record<ReportUrgency, () => string> = {
	normal: m.console_reports_urgency_normal,
	urgent: m.console_reports_urgency_urgent
};

const DECISION_LABELS: Record<ReportDecision, () => string> = {
	no_action: m.console_reports_decision_no_action,
	edited: m.console_reports_decision_edited,
	media_removed: m.console_reports_decision_media_removed,
	text_redacted: m.console_reports_decision_text_redacted,
	rejected_unfounded: m.console_reports_decision_rejected_unfounded,
	other: m.console_reports_decision_other
};

const EVENT_LABELS: Record<string, () => string> = {
	received: m.console_reports_event_received,
	acknowledged: m.console_reports_event_acknowledged,
	assessment: m.console_reports_event_assessment,
	urgency_set: m.console_reports_event_urgency_set,
	assigned: m.console_reports_event_assigned,
	decided: m.console_reports_event_decided,
	reporter_informed: m.console_reports_event_reporter_informed,
	authors_informed: m.console_reports_event_authors_informed,
	note: m.console_reports_event_note,
	closed: m.console_reports_event_closed,
	reopened: m.console_reports_event_reopened,
	case_file_deleted: m.console_reports_event_case_file_deleted
};

const AFFECTED_LABELS: Record<AffectedKind, () => string> = {
	articles: m.console_reports_affected_articles,
	revisions: m.console_reports_affected_revisions,
	media: m.console_reports_affected_media,
	accounts: m.console_reports_affected_accounts,
	comments: m.console_reports_affected_comments
};

const TARGET_LABELS: Record<string, () => string> = {
	article: m.console_reports_target_article,
	revision: m.console_reports_target_revision,
	account: m.console_reports_target_account,
	comment: m.console_reports_target_comment,
	media: m.console_reports_target_media
};

function lookup(labels: Record<string, () => string>, key: string): string {
	return Object.hasOwn(labels, key) ? labels[key]() : m.console_reports_unknown_value();
}

export const describeStatus = (status: ReportStatus) => STATUS_LABELS[status]();
export const describeCategory = (category: ReportCategory) => CATEGORY_LABELS[category]();
export const describeUrgency = (urgency: ReportUrgency | null) =>
	urgency === null ? m.console_reports_urgency_unset() : URGENCY_LABELS[urgency]();
export const describeDecision = (decision: ReportDecision) => DECISION_LABELS[decision]();
export const describeEventKind = (kind: string) => lookup(EVENT_LABELS, kind);
export const describeAffectedKind = (kind: AffectedKind) => AFFECTED_LABELS[kind]();
export const describeTargetType = (type: string) => lookup(TARGET_LABELS, type);
export function describeEventValue(labels: 'urgency' | 'decision', value: string): string {
	return lookup(labels === 'urgency' ? URGENCY_LABELS : DECISION_LABELS, value);
}
