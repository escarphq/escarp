// SPDX-License-Identifier: AGPL-3.0-only

import {
	getApiJson,
	interpretResult,
	isRecord,
	type ApiOutcome,
	type ApiPath,
	type ApiResult
} from '#lib/api/client.ts';
import { readTimestamp } from '#lib/api/timestamps.ts';
import { sendAccountChange } from '#lib/features/account-settings/api.ts';
import { readAuthor, readString, type RevisionAuthor } from '#lib/features/articles/api.ts';
import { readChangeArticle, type ChangeArticle } from '#lib/features/changes/api.ts';
import { readCursorPage, type CursorPage } from '#lib/features/console/cursor-list.svelte.ts';
import { readComment, type Comment } from '#lib/features/discussions/api.ts';

const KNOWN_KINDS = ['comment_reply', 'article_changed', 'article_commented'] as const;

export type NotificationKind = (typeof KNOWN_KINDS)[number] | 'other';

export interface NotificationRevision {
	id: string;
	summary: string;
	summaryRedacted: boolean;
}

export interface AccountNotification {
	id: string;
	kind: NotificationKind;
	createdAt: string;
	read: boolean;
	article: ChangeArticle;
	actor: RevisionAuthor | null;
	revision: NotificationRevision | null;
	comment: Comment | null;
}

export interface UnreadCount {
	unread: number;
	capped: boolean;
}

const NOTIFICATIONS_PATH: ApiPath = '/api/v1/account/notifications';
const NOTIFICATIONS_PAGE_SIZE = 25;

function readRevision(value: unknown): NotificationRevision | null {
	if (!isRecord(value)) return null;
	const id = readString(value.id);
	if (id === null) return null;
	return {
		id,
		summary: readString(value.summary) ?? '',
		summaryRedacted: value.summary_redacted === true
	};
}

export function readNotification(value: unknown): AccountNotification | null {
	if (!isRecord(value)) return null;
	const id = readString(value.id);
	const kind = readString(value.kind);
	const createdAt = readTimestamp(value.created_at);
	const article = readChangeArticle(value.article);
	if (id === null || kind === null || createdAt === null || article === null) return null;
	if (typeof value.read !== 'boolean') return null;
	return {
		id,
		kind: KNOWN_KINDS.find((known) => known === kind) ?? 'other',
		createdAt,
		read: value.read,
		article,
		actor: readAuthor(value.actor),
		revision: readRevision(value.revision),
		comment: readComment(value.comment)
	};
}

export function readUnreadCount(body: unknown): UnreadCount | null {
	if (!isRecord(body)) return null;
	const { unread, capped } = body;
	if (typeof unread !== 'number' || !Number.isInteger(unread) || unread < 0) return null;
	return typeof capped === 'boolean' ? { unread, capped } : null;
}

export async function loadNotifications(
	unreadOnly: boolean,
	cursor: string | null
): Promise<ApiOutcome<CursorPage<AccountNotification>>> {
	const query = new URLSearchParams({ limit: String(NOTIFICATIONS_PAGE_SIZE) });
	if (unreadOnly) query.set('unread', 'true');
	if (cursor !== null) query.set('cursor', cursor);
	return interpretResult(await getApiJson(`${NOTIFICATIONS_PATH}?${query.toString()}`), (body) =>
		readCursorPage(body, 'notifications', readNotification)
	);
}

export async function loadUnreadCount(): Promise<ApiOutcome<UnreadCount>> {
	return interpretResult(await getApiJson(`${NOTIFICATIONS_PATH}/unread-count`), readUnreadCount);
}

export function markNotificationsRead(newestSeenId: string): Promise<ApiResult> {
	return sendAccountChange('POST', `${NOTIFICATIONS_PATH}/read`, { until: newestSeenId });
}
