// SPDX-License-Identifier: AGPL-3.0-only

import {
	getApiJson,
	interpretResult,
	isRecord,
	UNEXPECTED_RESPONSE,
	type ApiOutcome,
	type ApiResult
} from '#lib/api/client.ts';
import { readOptionalTimestamp, readTimestamp } from '#lib/api/timestamps.ts';
import { readCursorPage, type CursorPage } from '../cursor-list.svelte.ts';
import { readActor, readIdentityReference, type IdentityReference } from '../identities/api.ts';
import { readOptionalText } from '../notice/record.ts';
import { isOneOf } from '../reports/types.ts';
import { sendConsoleChange } from '../send-change.ts';
import { readCount } from '../values.ts';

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

export interface PendingAccount extends IdentityReference {
	displayName: string;
	registeredAt: string;
	verifiedAt: string | null;
	restricted: boolean | null;
}

export interface AdmissionSummary {
	admitted: number;
	waiting: number;
}

const ADMISSION_PAGE_SIZE = 25;
const USERNAME_FILTER_PATTERN = /^[A-Za-z0-9_.]{0,32}$/;

export function isUsernameFilter(username: string): boolean {
	return USERNAME_FILTER_PATTERN.test(username);
}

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

export function readPendingAccount(value: unknown): PendingAccount | null {
	const reference = readIdentityReference(value);
	if (reference === null || !isRecord(value)) return null;
	const { display_name: displayName, restricted } = value;
	const registeredAt = readTimestamp(value.registered_at);
	const verifiedAt = readOptionalTimestamp(value.verified_at);
	if (typeof displayName !== 'string' || registeredAt === null || verifiedAt === undefined) {
		return null;
	}
	if (restricted !== null && typeof restricted !== 'boolean') return null;
	return { ...reference, displayName, registeredAt, verifiedAt, restricted };
}

export function readAdmissionSummary(body: unknown): AdmissionSummary | null {
	if (!isRecord(body)) return null;
	const admitted = readCount(body.admitted);
	const waiting = readCount(body.waiting);
	return admitted === null || waiting === null ? null : { admitted, waiting };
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

export async function loadPendingAccounts(
	username: string,
	cursor: string | null
): Promise<ApiOutcome<CursorPage<PendingAccount>>> {
	const query = new URLSearchParams({ limit: String(ADMISSION_PAGE_SIZE) });
	if (username) query.set('username', username);
	if (cursor !== null) query.set('cursor', cursor);
	return interpretResult(
		await getApiJson(`/api/v1/instance/admissions/pending?${query.toString()}`),
		(body) => readCursorPage(body, 'accounts', readPendingAccount)
	);
}

export async function loadAdmissionSummary(): Promise<ApiOutcome<AdmissionSummary>> {
	return interpretResult(
		await getApiJson('/api/v1/instance/admissions/summary'),
		readAdmissionSummary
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
