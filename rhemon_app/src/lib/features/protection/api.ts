// SPDX-License-Identifier: AGPL-3.0-only

import {
	getApiJson,
	interpretResult,
	isRecord,
	loadPublicApiJson,
	type ApiOutcome,
	type ApiPath
} from '#lib/api/client.ts';
import { readOptionalTimestamp, readTimestamp } from '#lib/api/timestamps.ts';

export interface Protection {
	id: string;
	reason: string;
	createdAt: string;
	expiresAt: string | null;
}

export interface ProtectionState {
	protection: Protection | null;
	canEdit: boolean | null;
}

export function resolveProtectionPath(article: string): ApiPath {
	return `/api/v1/articles/${encodeURIComponent(article)}/protection`;
}

function readProtection(value: unknown): Protection | null {
	if (!isRecord(value)) return null;
	const { id, reason } = value;
	const createdAt = readTimestamp(value.created_at);
	const expiresAt = readOptionalTimestamp(value.expires_at);
	if (typeof id !== 'string' || typeof reason !== 'string') return null;
	if (createdAt === null || expiresAt === undefined) return null;
	return { id, reason, createdAt, expiresAt };
}

export function readProtectionState(body: unknown): ProtectionState | null {
	if (!isRecord(body)) return null;
	const canEdit = typeof body.can_edit === 'boolean' ? body.can_edit : null;
	if (body.protection === null) return { protection: null, canEdit };
	const protection = readProtection(body.protection);
	return protection && { protection, canEdit };
}

export async function loadProtection(
	article: string,
	signedIn: boolean,
	signal: AbortSignal
): Promise<ApiOutcome<ProtectionState>> {
	const path = resolveProtectionPath(article);
	const result = signedIn
		? await getApiJson(path, signal)
		: await loadPublicApiJson(fetch, path, signal);
	return interpretResult(result, readProtectionState);
}
