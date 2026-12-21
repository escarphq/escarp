// SPDX-License-Identifier: AGPL-3.0-only

import { getApiJson, interpretResult, isRecord, type ApiOutcome } from '#lib/api/client.ts';
import { readOptionalTimestamp, readTimestamp } from '#lib/api/timestamps.ts';

export interface OwnRestriction {
	id: string;
	reason: string;
	createdAt: string;
	expiresAt: string | null;
}

export interface OwnRestrictionState {
	restriction: OwnRestriction | null;
}

function readRestriction(value: unknown): OwnRestriction | null {
	if (!isRecord(value)) return null;
	const { id, reason } = value;
	const createdAt = readTimestamp(value.created_at);
	const expiresAt = readOptionalTimestamp(value.expires_at);
	if (typeof id !== 'string' || typeof reason !== 'string') return null;
	if (createdAt === null || expiresAt === undefined) return null;
	return { id, reason, createdAt, expiresAt };
}

export function readOwnRestrictionState(body: unknown): OwnRestrictionState | null {
	if (!isRecord(body)) return null;
	if (body.restriction === null) return { restriction: null };
	const restriction = readRestriction(body.restriction);
	return restriction && { restriction };
}

export async function loadOwnRestriction(
	signal: AbortSignal
): Promise<ApiOutcome<OwnRestrictionState>> {
	return interpretResult(
		await getApiJson('/api/v1/account/restriction', signal),
		readOwnRestrictionState
	);
}
