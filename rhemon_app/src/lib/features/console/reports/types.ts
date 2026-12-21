// SPDX-License-Identifier: AGPL-3.0-only

export const REPORT_STATUSES = [
	'received',
	'acknowledged',
	'in_review',
	'decided',
	'closed'
] as const;
export const REPORT_CATEGORIES = ['copyright', 'privacy', 'personality_rights', 'other'] as const;
export const REPORT_URGENCIES = ['normal', 'urgent'] as const;
export const REPORT_DECISIONS = [
	'no_action',
	'edited',
	'media_removed',
	'text_redacted',
	'rejected_unfounded',
	'other'
] as const;
export const REPORT_TARGET_TYPES = ['article', 'revision', 'account', 'comment', 'media'] as const;
export const BASE_AFFECTED_KINDS = ['articles', 'revisions', 'media'] as const;
export const EXTENDED_AFFECTED_KINDS = ['accounts', 'comments'] as const;

export type ReportStatus = (typeof REPORT_STATUSES)[number];
export type ReportCategory = (typeof REPORT_CATEGORIES)[number];
export type ReportUrgency = (typeof REPORT_URGENCIES)[number];
export type ReportDecision = (typeof REPORT_DECISIONS)[number];
export type ReportTargetType = (typeof REPORT_TARGET_TYPES)[number];
export type AffectedKind =
	(typeof BASE_AFFECTED_KINDS)[number] | (typeof EXTENDED_AFFECTED_KINDS)[number];

export type ReportAffected = Record<AffectedKind, readonly string[]>;

export interface ReportTarget {
	type: string;
	id: string;
}

export interface ReportCase {
	id: string;
	reference: string;
	category: ReportCategory;
	status: ReportStatus;
	urgency: ReportUrgency | null;
	decision: ReportDecision | null;
	affected: ReportAffected;
	assignedId: string | null;
	assignedUsername: string | null;
	receivedAt: string;
	acknowledgedAt: string | null;
	assessedAt: string | null;
	decidedAt: string | null;
	closedAt: string | null;
	caseFileDeletedAt: string | null;
	target: ReportTarget | null;
}

export interface ReportCaseFile {
	targetUrl: string;
	description: string;
	contactEmail: string;
}

export interface ReportCaseEvent {
	id: string;
	kind: string;
	actorUsername: string | null;
	statusAfter: ReportStatus;
	urgency: string | null;
	decision: string | null;
	assignedId: string | null;
	hasNote: boolean;
	note: string | null;
	createdAt: string;
}

export interface ReportCaseDetail {
	case: ReportCase;
	caseFile: ReportCaseFile | null;
	events: readonly ReportCaseEvent[];
}

export interface ReportCasePage {
	cases: readonly ReportCase[];
	nextCursor: string | null;
}

export function isOneOf<Value extends string>(
	values: readonly Value[],
	candidate: unknown
): candidate is Value {
	return typeof candidate === 'string' && (values as readonly string[]).includes(candidate);
}
