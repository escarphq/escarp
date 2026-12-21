// SPDX-License-Identifier: AGPL-3.0-only

import {
	getApiJson,
	interpretResult,
	isRecord,
	type ApiOutcome,
	type ApiResult
} from '#lib/api/client.ts';
import { readContentLanguage } from '#lib/features/documents/content-language.ts';
import {
	readProtectionState,
	resolveProtectionPath,
	type ProtectionState
} from '#lib/features/protection/api.ts';
import { readCursorPage, type CursorPage } from '../cursor-list.svelte.ts';
import { isPast } from '../notice/end-time.ts';
import { toNoticePayload, type ModerationNotice } from '../notice/notice.ts';
import { readNoticeRecord, readOptionalText, type NoticeRecord } from '../notice/record.ts';
import { sendConsoleChange } from '../send-change.ts';

export interface ProtectedArticle {
	id: string;
	language: string;
	slug: string | null;
	title: string;
}

export interface ArticleProtection extends ProtectionState {
	article: ProtectedArticle;
}

export interface ProtectionEntry extends NoticeRecord {
	endKind: string | null;
}

export interface ListedProtection extends ProtectionEntry {
	article: ProtectedArticle;
}

export type ProtectionFilter = 'active' | 'all';
export type ProtectionPhase = 'active' | 'expired' | 'lifted' | 'replaced';

const PROTECTION_PAGE_SIZE = 25;
const REPLACED_KIND = 'replaced';

export function readProtectedArticle(value: unknown): ProtectedArticle | null {
	if (!isRecord(value) || typeof value.id !== 'string') return null;
	return {
		id: value.id,
		language: readContentLanguage(value.language),
		slug: typeof value.slug === 'string' ? value.slug : null,
		title: typeof value.title === 'string' ? value.title : ''
	};
}

export function readArticleProtection(body: unknown): ArticleProtection | null {
	const state = readProtectionState(body);
	const article = isRecord(body) ? readProtectedArticle(body.article) : null;
	return state && article && { ...state, article };
}

export function readProtectionEntry(value: unknown): ProtectionEntry | null {
	const record = readNoticeRecord(value);
	const endKind = isRecord(value) ? readOptionalText(value.end_kind) : undefined;
	return record === null || endKind === undefined ? null : { ...record, endKind };
}

export function readListedProtection(value: unknown): ListedProtection | null {
	const entry = readProtectionEntry(value);
	const article = isRecord(value) ? readProtectedArticle(value.article) : null;
	return entry && article && { ...entry, article };
}

export function findProtectionPhase(
	{ endedAt, endKind, expiresAt }: ProtectionEntry,
	now: Date
): ProtectionPhase {
	if (endKind === REPLACED_KIND) return 'replaced';
	if (endKind !== null) return 'lifted';
	return endedAt !== null || isPast(expiresAt, now) ? 'expired' : 'active';
}

function createPageQuery(cursor: string | null, filter?: ProtectionFilter): string {
	const query = new URLSearchParams({ limit: String(PROTECTION_PAGE_SIZE) });
	if (filter) query.set('state', filter);
	if (cursor !== null) query.set('cursor', cursor);
	return query.toString();
}

export async function loadArticleProtection(
	article: string
): Promise<ApiOutcome<ArticleProtection>> {
	return interpretResult(await getApiJson(resolveProtectionPath(article)), readArticleProtection);
}

export async function loadProtectionHistory(
	article: string,
	cursor: string | null
): Promise<ApiOutcome<CursorPage<ProtectionEntry>>> {
	return interpretResult(
		await getApiJson(
			`/api/v1/articles/${encodeURIComponent(article)}/protections?${createPageQuery(cursor)}`
		),
		(body) => readCursorPage(body, 'protections', readProtectionEntry)
	);
}

export async function loadProtections(
	filter: ProtectionFilter,
	cursor: string | null
): Promise<ApiOutcome<CursorPage<ListedProtection>>> {
	return interpretResult(
		await getApiJson(`/api/v1/protections?${createPageQuery(cursor, filter)}`),
		(body) => readCursorPage(body, 'protections', readListedProtection)
	);
}

export function protectArticle(article: string, notice: ModerationNotice): Promise<ApiResult> {
	return sendConsoleChange('PUT', resolveProtectionPath(article), toNoticePayload(notice));
}

export function liftProtection(article: string): Promise<ApiResult> {
	return sendConsoleChange('DELETE', resolveProtectionPath(article));
}
