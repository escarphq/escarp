// SPDX-License-Identifier: AGPL-3.0-only

import {
	getApiJson,
	interpretResult,
	isRecord,
	type ApiOutcome,
	type ApiResult
} from '#lib/api/client.ts';
import { readCursorPage, type CursorPage } from '../cursor-list.svelte.ts';
import { readIdentityReference, type IdentityReference } from '../identities/api.ts';
import { toNoticePayload, type ModerationNotice } from '../notice/notice.ts';
import { readNoticeRecord, readOptionalText, type NoticeRecord } from '../notice/record.ts';
import { sendConsoleChange } from '../send-change.ts';

export interface Restriction extends NoticeRecord {
	identity: IdentityReference;
	endNote: string | null;
	state: string;
}

export type RestrictionFilter = 'active' | 'all';

export const ACTIVE_RESTRICTION = 'active';

const RESTRICTION_PAGE_SIZE = 25;

export function readRestriction(value: unknown): Restriction | null {
	const record = readNoticeRecord(value);
	if (record === null || !isRecord(value)) return null;
	const identity = readIdentityReference(value.identity);
	const endNote = readOptionalText(value.end_note);
	if (identity === null || endNote === undefined || typeof value.state !== 'string') return null;
	return { ...record, identity, endNote, state: value.state };
}

function readRestrictionPage(body: unknown): CursorPage<Restriction> | null {
	return readCursorPage(body, 'restrictions', readRestriction);
}

function createPageQuery(cursor: string | null, filter?: RestrictionFilter): string {
	const query = new URLSearchParams({ limit: String(RESTRICTION_PAGE_SIZE) });
	if (filter) query.set('state', filter);
	if (cursor !== null) query.set('cursor', cursor);
	return query.toString();
}

export async function loadRestrictions(
	filter: RestrictionFilter,
	cursor: string | null
): Promise<ApiOutcome<CursorPage<Restriction>>> {
	return interpretResult(
		await getApiJson(`/api/v1/restrictions?${createPageQuery(cursor, filter)}`),
		readRestrictionPage
	);
}

export async function loadIdentityRestrictions(
	identityId: string,
	cursor: string | null
): Promise<ApiOutcome<CursorPage<Restriction>>> {
	return interpretResult(
		await getApiJson(
			`/api/v1/identities/${encodeURIComponent(identityId)}/restrictions?${createPageQuery(cursor)}`
		),
		readRestrictionPage
	);
}

export function restrictIdentity(identityId: string, notice: ModerationNotice): Promise<ApiResult> {
	return sendConsoleChange(
		'POST',
		`/api/v1/identities/${encodeURIComponent(identityId)}/restrictions`,
		toNoticePayload(notice)
	);
}

export function liftRestriction(
	restrictionId: string,
	internalNote: string | null
): Promise<ApiResult> {
	return sendConsoleChange(
		'POST',
		`/api/v1/restrictions/${encodeURIComponent(restrictionId)}/lift`,
		{ internal_note: internalNote }
	);
}
