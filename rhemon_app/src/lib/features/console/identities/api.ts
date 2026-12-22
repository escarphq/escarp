// SPDX-License-Identifier: AGPL-3.0-only

import {
	getApiJson,
	interpretResult,
	isRecord,
	readAll,
	type ApiOutcome
} from '#lib/api/client.ts';
import { readTimestamp } from '#lib/api/timestamps.ts';
import { readCursorPage, type CursorPage } from '../cursor-list.svelte.ts';

export interface IdentityReference {
	id: string;
	username: string;
}

export interface Identity extends IdentityReference {
	displayName: string;
	kind: string;
	verified: boolean;
	restricted: boolean | null;
}

export interface ListedIdentity extends Identity {
	createdAt: string;
}

export const IDENTITY_SEARCH_LIMIT = 20;
export const IDENTITY_PAGE_SIZE = 25;
export const ASSIGNABLE_IDENTITY_LIMIT = 100;

export function readIdentityReference(value: unknown): IdentityReference | null {
	if (!isRecord(value)) return null;
	const { id, username } = value;
	return typeof id === 'string' && typeof username === 'string' ? { id, username } : null;
}

export function readActor(value: unknown): IdentityReference | null | undefined {
	return value === null ? null : (readIdentityReference(value) ?? undefined);
}

function readIdentity(value: unknown): Identity | null {
	const reference = readIdentityReference(value);
	if (reference === null || !isRecord(value)) return null;
	const { display_name: displayName, kind, verified, restricted } = value;
	if (typeof displayName !== 'string' || typeof kind !== 'string') return null;
	if (typeof verified !== 'boolean') return null;
	if (restricted !== null && typeof restricted !== 'boolean') return null;
	return { ...reference, displayName, kind, verified, restricted };
}

export function readListedIdentity(value: unknown): ListedIdentity | null {
	const identity = readIdentity(value);
	if (identity === null || !isRecord(value)) return null;
	const createdAt = readTimestamp(value.created_at);
	return createdAt === null ? null : { ...identity, createdAt };
}

export function readIdentities(body: unknown): Identity[] | null {
	return isRecord(body) ? readAll(body.identities, readIdentity) : null;
}

export function normalizeUsernameQuery(input: string): string {
	return input.trim().replace(/^@/, '');
}

export async function searchIdentities(username: string): Promise<ApiOutcome<Identity[]>> {
	const query = new URLSearchParams({ query: username, limit: String(IDENTITY_SEARCH_LIMIT) });
	return interpretResult(
		await getApiJson(`/api/v1/identities?${query.toString()}`),
		readIdentities
	);
}

export async function loadIdentityPage(
	cursor: string | null
): Promise<ApiOutcome<CursorPage<ListedIdentity>>> {
	const query = new URLSearchParams({ limit: String(IDENTITY_PAGE_SIZE) });
	if (cursor !== null) query.set('cursor', cursor);
	return interpretResult(await getApiJson(`/api/v1/identities?${query.toString()}`), (body) =>
		readCursorPage(body, 'identities', readListedIdentity)
	);
}

export async function loadIdentity(identityId: string): Promise<ApiOutcome<Identity>> {
	return interpretResult(
		await getApiJson(`/api/v1/identities/${encodeURIComponent(identityId)}`),
		readIdentity
	);
}

export async function listReportHandlers(): Promise<ApiOutcome<Identity[]>> {
	const query = new URLSearchParams({
		permission: 'reports.manage',
		limit: String(ASSIGNABLE_IDENTITY_LIMIT)
	});
	return interpretResult(
		await getApiJson(`/api/v1/identities?${query.toString()}`),
		readIdentities
	);
}

export async function findIdentity(username: string): Promise<ApiOutcome<Identity | null>> {
	const found = await searchIdentities(username);
	if (!found.ok) return found;
	const searched = username.toLowerCase();
	const identity = found.value.find((candidate) => candidate.username.toLowerCase() === searched);
	return { ok: true, value: identity ?? null };
}
