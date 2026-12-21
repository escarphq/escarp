// SPDX-License-Identifier: AGPL-3.0-only

import { isRecord } from '#lib/api/client.ts';
import { readOptionalTimestamp, readTimestamp } from '#lib/api/timestamps.ts';
import { readActor, type IdentityReference } from '../identities/api.ts';

export interface NoticeRecord {
	id: string;
	reason: string;
	internalNote: string | null;
	createdBy: IdentityReference | null;
	createdAt: string;
	expiresAt: string | null;
	endedBy: IdentityReference | null;
	endedAt: string | null;
}

export function readOptionalText(value: unknown): string | null | undefined {
	if (value === null) return null;
	return typeof value === 'string' ? value : undefined;
}

export function readNoticeRecord(value: unknown): NoticeRecord | null {
	if (!isRecord(value)) return null;
	const { id, reason } = value;
	const internalNote = readOptionalText(value.internal_note);
	const createdBy = readActor(value.created_by);
	const createdAt = readTimestamp(value.created_at);
	const expiresAt = readOptionalTimestamp(value.expires_at);
	const endedBy = readActor(value.ended_by);
	const endedAt = readOptionalTimestamp(value.ended_at);
	if (typeof id !== 'string' || typeof reason !== 'string' || createdAt === null) return null;
	if (internalNote === undefined || createdBy === undefined || expiresAt === undefined) return null;
	if (endedBy === undefined || endedAt === undefined) return null;
	return { id, reason, internalNote, createdBy, createdAt, expiresAt, endedBy, endedAt };
}
