// SPDX-License-Identifier: AGPL-3.0-only

import {
	interpretResult,
	isRecord,
	loadPublicApiJson,
	postApiJson,
	type ApiFetch,
	type ApiOutcome
} from '#lib/api/client.ts';
import { readReportContact, type ReportContactLoad } from './contact.ts';

export type ReportCategory = 'copyright' | 'privacy' | 'personality_rights' | 'other';

export type ReportTargetType = 'article' | 'revision' | 'account' | 'comment' | 'media';

export interface ReportTarget {
	type: ReportTargetType;
	id: string;
}

export interface ReportRequest {
	category: ReportCategory;
	targetUrl: string;
	description: string;
	contactEmail: string;
	target?: ReportTarget;
}

const CONTACT_TIMEOUT_MS = 10_000;
const MAX_CASE_REFERENCE_LENGTH = 64;

export async function loadReportContact(fetch: ApiFetch, appUrl: URL): Promise<ReportContactLoad> {
	const result = await loadPublicApiJson(
		fetch,
		'/api/v1/reports/contact',
		AbortSignal.timeout(CONTACT_TIMEOUT_MS)
	);
	if (!result.ok) return { status: 'unavailable' };
	const contact = readReportContact(result.body, appUrl);
	return contact ? { status: 'ready', contact } : { status: 'unavailable' };
}

export async function submitReport(request: ReportRequest): Promise<ApiOutcome<string>> {
	const result = await postApiJson('/api/v1/reports', {
		category: request.category,
		target_url: request.targetUrl,
		description: request.description,
		contact_email: request.contactEmail,
		...(request.target ? { target: request.target } : {})
	});
	return interpretResult(result, readCaseReference);
}

function readCaseReference(body: unknown): string | null {
	if (!isRecord(body)) return null;
	const reference = body.case_reference;
	if (typeof reference !== 'string') return null;
	return reference.length > 0 && reference.length <= MAX_CASE_REFERENCE_LENGTH ? reference : null;
}
