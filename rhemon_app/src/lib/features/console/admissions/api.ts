// SPDX-License-Identifier: AGPL-3.0-only

import {
	getApiJson,
	interpretResult,
	isRecord,
	UNEXPECTED_RESPONSE,
	type ApiOutcome,
	type ApiResult
} from '#lib/api/client.ts';
import { readCursorPage, type CursorPage } from '../cursor-list.svelte.ts';
import { readActor, readIdentityReference, type IdentityReference } from '../identities/api.ts';
import { readOptionalText } from '../notice/record.ts';
import { isOneOf } from '../reports/types.ts';
import { sendConsoleChange } from '../send-change.ts';

export const ADMISSION_SOURCES = ['invitation', 'administrator', 'command_line'] as const;

export type AdmissionSource = (typeof ADMISSION_SOURCES)[number];

export interface Admission {
	id: string;
	account: IdentityReference;
	source: AdmissionSource;
	invitationId: string | null;
	grantedBy: IdentityReference | null;
	grantedAt: string;
}

export interface AdmissionFilter {
	username: string;
	source: AdmissionSource | null;
}

const ADMISSION_PAGE_SIZE = 25;

export function readAdmission(value: unknown): Admission | null {
	if (!isRecord(value)) return null;
	const account = readIdentityReference(value.account);
	const invitationId = readOptionalText(value.invitation_id);
	const grantedBy = readActor(value.granted_by);
	if (account === null || !isOneOf(ADMISSION_SOURCES, value.source)) return null;
	if (invitationId === undefined || grantedBy === undefined) return null;
	if (typeof value.granted_at !== 'string') return null;
	return {
		id: account.id,
		account,
		source: value.source,
		invitationId,
		grantedBy,
		grantedAt: value.granted_at
	};
}

function readAdmissionResponse(body: unknown): Admission | null | undefined {
	if (!isRecord(body)) return undefined;
	return body.admission === null ? null : (readAdmission(body.admission) ?? undefined);
}

function admissionPath(identityId: string): `/api/v1/${string}` {
	return `/api/v1/instance/admissions/${encodeURIComponent(identityId)}`;
}

export async function loadAdmissions(
	filter: AdmissionFilter,
	cursor: string | null
): Promise<ApiOutcome<CursorPage<Admission>>> {
	const query = new URLSearchParams({ limit: String(ADMISSION_PAGE_SIZE) });
	if (filter.username) query.set('username', filter.username);
	if (filter.source) query.set('source', filter.source);
	if (cursor !== null) query.set('cursor', cursor);
	return interpretResult(
		await getApiJson(`/api/v1/instance/admissions?${query.toString()}`),
		(body) => readCursorPage(body, 'admissions', readAdmission)
	);
}

export async function loadAdmission(identityId: string): Promise<ApiOutcome<Admission | null>> {
	const result = await getApiJson(admissionPath(identityId));
	if (!result.ok) return result;
	const admission = readAdmissionResponse(result.body);
	return admission === undefined
		? { ok: false, failure: UNEXPECTED_RESPONSE }
		: { ok: true, value: admission };
}

export async function grantAdmission(identityId: string): Promise<ApiOutcome<Admission>> {
	return interpretResult(await sendConsoleChange('PUT', admissionPath(identityId)), (body) =>
		isRecord(body) ? readAdmission(body.admission) : null
	);
}

export function withdrawAdmission(identityId: string): Promise<ApiResult> {
	return sendConsoleChange('DELETE', admissionPath(identityId));
}
