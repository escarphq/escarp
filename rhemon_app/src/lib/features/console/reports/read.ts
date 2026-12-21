// SPDX-License-Identifier: AGPL-3.0-only

import { isRecord, readAll } from '#lib/api/client.ts';
import {
	BASE_AFFECTED_KINDS,
	EXTENDED_AFFECTED_KINDS,
	REPORT_CATEGORIES,
	REPORT_DECISIONS,
	REPORT_STATUSES,
	REPORT_URGENCIES,
	isOneOf,
	type AffectedKind,
	type ReportAffected,
	type ReportCase,
	type ReportCaseDetail,
	type ReportCaseEvent,
	type ReportCaseFile,
	type ReportCasePage,
	type ReportTarget
} from './types.ts';

const AFFECTED_KINDS: readonly AffectedKind[] = [
	...BASE_AFFECTED_KINDS,
	...EXTENDED_AFFECTED_KINDS
];

function readNullableString(value: unknown): string | null | undefined {
	if (value === null || value === undefined) return null;
	return typeof value === 'string' ? value : undefined;
}

function readAffected(value: unknown): ReportAffected {
	const source = isRecord(value) ? value : {};
	const affected = {} as Record<AffectedKind, readonly string[]>;
	for (const kind of AFFECTED_KINDS) {
		const identifiers = source[kind];
		affected[kind] = Array.isArray(identifiers)
			? identifiers.filter((identifier): identifier is string => typeof identifier === 'string')
			: [];
	}
	return affected;
}

function readTarget(value: unknown): ReportTarget | null {
	if (!isRecord(value)) return null;
	const { type, id } = value;
	return typeof type === 'string' && typeof id === 'string' ? { type, id } : null;
}

export function readReportCase(value: unknown): ReportCase | null {
	if (!isRecord(value)) return null;
	const reference = value.case_reference;
	const { category, status } = value;
	const urgency = readNullableString(value.urgency);
	const decision = readNullableString(value.decision);
	const assignedId = readNullableString(value.assigned_to);
	const assignedUsername = readNullableString(value.assigned_username);
	const acknowledgedAt = readNullableString(value.acknowledged_at);
	const assessedAt = readNullableString(value.assessed_at);
	const decidedAt = readNullableString(value.decided_at);
	const closedAt = readNullableString(value.closed_at);
	const caseFileDeletedAt = readNullableString(value.case_file_deleted_at);
	if (
		typeof value.id !== 'string' ||
		typeof reference !== 'string' ||
		typeof value.received_at !== 'string' ||
		!isOneOf(REPORT_CATEGORIES, category) ||
		!isOneOf(REPORT_STATUSES, status) ||
		urgency === undefined ||
		decision === undefined ||
		assignedId === undefined ||
		assignedUsername === undefined ||
		acknowledgedAt === undefined ||
		assessedAt === undefined ||
		decidedAt === undefined ||
		closedAt === undefined ||
		caseFileDeletedAt === undefined ||
		(urgency !== null && !isOneOf(REPORT_URGENCIES, urgency)) ||
		(decision !== null && !isOneOf(REPORT_DECISIONS, decision))
	) {
		return null;
	}
	return {
		id: value.id,
		reference,
		category,
		status,
		urgency,
		decision,
		affected: readAffected(value.affected),
		assignedId,
		assignedUsername,
		receivedAt: value.received_at,
		acknowledgedAt,
		assessedAt,
		decidedAt,
		closedAt,
		caseFileDeletedAt,
		target: readTarget(value.target)
	};
}

export function readReportCaseFile(value: unknown): ReportCaseFile | null {
	if (!isRecord(value)) return null;
	const { target_url: targetUrl, description, contact_email: contactEmail } = value;
	if (
		typeof targetUrl !== 'string' ||
		typeof description !== 'string' ||
		typeof contactEmail !== 'string'
	) {
		return null;
	}
	return { targetUrl, description, contactEmail };
}

export function readReportCaseEvent(value: unknown): ReportCaseEvent | null {
	if (!isRecord(value)) return null;
	const urgency = readNullableString(value.urgency);
	const decision = readNullableString(value.decision);
	const assignedId = readNullableString(value.assigned_to);
	const note = readNullableString(value.note);
	const actorUsername = readNullableString(value.actor_username);
	const { id, kind, status_after: statusAfter } = value;
	if (
		typeof id !== 'string' ||
		typeof kind !== 'string' ||
		typeof value.created_at !== 'string' ||
		typeof value.has_note !== 'boolean' ||
		!isOneOf(REPORT_STATUSES, statusAfter) ||
		urgency === undefined ||
		decision === undefined ||
		assignedId === undefined ||
		note === undefined ||
		actorUsername === undefined
	) {
		return null;
	}
	return {
		id,
		kind,
		actorUsername,
		statusAfter,
		urgency,
		decision,
		assignedId,
		hasNote: value.has_note,
		note,
		createdAt: value.created_at
	};
}

export function readReportCasePage(body: unknown): ReportCasePage | null {
	if (!isRecord(body)) return null;
	const cases = readAll(body.cases, readReportCase);
	const nextCursor = readNullableString(body.next_cursor);
	return cases && nextCursor !== undefined ? { cases, nextCursor } : null;
}

export function readReportCaseDetail(body: unknown): ReportCaseDetail | null {
	if (!isRecord(body)) return null;
	const reportCase = readReportCase(body.case);
	const events = readAll(body.events, readReportCaseEvent);
	const caseFile = body.case_file === null ? null : readReportCaseFile(body.case_file);
	if (!reportCase || !events || (caseFile === null && body.case_file !== null)) return null;
	return { case: reportCase, caseFile, events };
}

export function readCreatedEvent(
	body: unknown
): { case: ReportCase; event: ReportCaseEvent } | null {
	if (!isRecord(body)) return null;
	const reportCase = readReportCase(body.case);
	const event = readReportCaseEvent(body.event);
	return reportCase && event ? { case: reportCase, event } : null;
}
