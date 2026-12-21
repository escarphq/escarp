// SPDX-License-Identifier: AGPL-3.0-only

import {
	getApiJson,
	interpretResult,
	sendApiJson,
	type ApiOutcome,
	type ApiPath,
	type ApiResult
} from '#lib/api/client.ts';
import { CSRF_TOKEN_HEADER, loadCsrfToken } from '#lib/features/auth/api.ts';
import { buildApiSearch, type ReportFilters } from './filters.ts';
import { readCreatedEvent, readReportCaseDetail, readReportCasePage } from './read.ts';
import type {
	AffectedKind,
	ReportCase,
	ReportCaseDetail,
	ReportCaseEvent,
	ReportCasePage,
	ReportDecision,
	ReportUrgency
} from './types.ts';

export interface ReportEventRequest {
	kind: string;
	note?: string;
	urgency?: ReportUrgency;
	decision?: ReportDecision;
	assigned_to?: string;
	affected?: Partial<Record<AffectedKind, readonly string[]>>;
}

export interface CreatedReportEvent {
	case: ReportCase;
	event: ReportCaseEvent;
}

function casePath(reference: string): ApiPath {
	return `/api/v1/reports/${encodeURIComponent(reference)}`;
}

export async function loadReportCases(
	filters: ReportFilters,
	cursor: string | null,
	extended: boolean,
	signal?: AbortSignal
): Promise<ApiOutcome<ReportCasePage>> {
	const path = `/api/v1/reports${buildApiSearch(filters, cursor, extended)}` as ApiPath;
	return interpretResult(await getApiJson(path, signal), readReportCasePage);
}

export async function loadReportCase(
	reference: string,
	signal?: AbortSignal
): Promise<ApiOutcome<ReportCaseDetail>> {
	return interpretResult(await getApiJson(casePath(reference), signal), readReportCaseDetail);
}

export async function addReportEvent(
	reference: string,
	request: ReportEventRequest
): Promise<ApiOutcome<CreatedReportEvent>> {
	const result = await mutate('POST', `${casePath(reference)}/events` as ApiPath, request);
	return interpretResult(result, readCreatedEvent);
}

export async function deleteReportCaseFile(reference: string): Promise<ApiOutcome<null>> {
	const result = await mutate('DELETE', `${casePath(reference)}/case-file` as ApiPath);
	return result.ok ? { ok: true, value: null } : result;
}

async function mutate(
	method: 'POST' | 'DELETE',
	path: ApiPath,
	payload?: unknown
): Promise<ApiResult> {
	const csrfToken = await loadCsrfToken();
	if (!csrfToken.ok) return csrfToken;
	return sendApiJson(method, path, payload, { [CSRF_TOKEN_HEADER]: csrfToken.token });
}
