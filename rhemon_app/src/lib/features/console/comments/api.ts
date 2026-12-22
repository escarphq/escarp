// SPDX-License-Identifier: AGPL-3.0-only

import {
	getApiJson,
	interpretResult,
	isRecord,
	type ApiOutcome,
	type ApiPath,
	type ApiResult
} from '#lib/api/client.ts';
import { readOptionalTimestamp, readTimestamp } from '#lib/api/timestamps.ts';
import { readCursorPage, type CursorPage } from '../cursor-list.svelte.ts';
import { readIdentityReference, type IdentityReference } from '../identities/api.ts';
import { readOptionalText } from '../notice/record.ts';
import { isOneOf } from '../reports/types.ts';
import { sendConsoleChange } from '../send-change.ts';

export const COMMENT_STATES = ['visible', 'removed', 'erased'] as const;

export type CommentState = (typeof COMMENT_STATES)[number];

export type CommentDeletion = 'author' | 'moderator' | 'other';

export interface CommentArticle {
	id: string;
	language: string;
	slug: string;
	title: string;
	titleRedacted: boolean;
}

export interface ModeratedComment {
	id: string;
	article: CommentArticle;
	parentId: string | null;
	author: IdentityReference;
	createdAt: string;
	editedAt: string | null;
	state: CommentState;
	deleted: CommentDeletion | null;
	deletedAt: string | null;
	excerpt: string | null;
	excerptTruncated: boolean;
}

export interface CommentFilter {
	article: string | null;
	state: CommentState | null;
	author: IdentityReference | null;
}

const COMMENT_PAGE_SIZE = 25;

function readArticle(value: unknown): CommentArticle | null {
	if (!isRecord(value)) return null;
	const { id, language, slug, title, title_redacted: titleRedacted } = value;
	if (typeof id !== 'string' || typeof language !== 'string' || typeof slug !== 'string') {
		return null;
	}
	if (typeof title !== 'string' || typeof titleRedacted !== 'boolean') return null;
	return { id, language, slug, title: titleRedacted ? '' : title, titleRedacted };
}

function readDeletion(value: unknown): CommentDeletion | null | undefined {
	if (value === null) return null;
	if (value === 'author' || value === 'moderator') return value;
	return typeof value === 'string' ? 'other' : undefined;
}

export function readModeratedComment(value: unknown): ModeratedComment | null {
	if (!isRecord(value) || typeof value.id !== 'string') return null;
	const article = readArticle(value.article);
	const author = readIdentityReference(value.author);
	const parentId = readOptionalText(value.parent_id);
	const createdAt = readTimestamp(value.created_at);
	const editedAt = readOptionalTimestamp(value.edited_at);
	const deleted = readDeletion(value.deleted);
	const deletedAt = readOptionalTimestamp(value.deleted_at);
	const excerpt = readOptionalText(value.excerpt);
	const { state, excerpt_truncated: excerptTruncated } = value;
	if (article === null || author === null || createdAt === null) return null;
	if (parentId === undefined || editedAt === undefined || deletedAt === undefined) return null;
	if (deleted === undefined || excerpt === undefined || !isOneOf(COMMENT_STATES, state)) {
		return null;
	}
	if (excerptTruncated !== null && typeof excerptTruncated !== 'boolean') return null;
	const visible = state === 'visible';
	return {
		id: value.id,
		article,
		parentId,
		author,
		createdAt,
		editedAt,
		state,
		deleted,
		deletedAt,
		excerpt: visible ? excerpt : null,
		excerptTruncated: visible && excerptTruncated === true
	};
}

export function createCommentQuery(filter: CommentFilter, cursor: string | null): string {
	const query = new URLSearchParams({ limit: String(COMMENT_PAGE_SIZE) });
	if (filter.article) query.set('article', filter.article);
	if (filter.state) query.set('state', filter.state);
	if (filter.author) query.set('author', filter.author.id);
	if (cursor !== null) query.set('cursor', cursor);
	return query.toString();
}

export async function loadModeratedComments(
	filter: CommentFilter,
	cursor: string | null
): Promise<ApiOutcome<CursorPage<ModeratedComment>>> {
	return interpretResult(
		await getApiJson(`/api/v1/comments?${createCommentQuery(filter, cursor)}`),
		(body) => readCursorPage(body, 'comments', readModeratedComment)
	);
}

function removalPath(commentId: string): ApiPath {
	return `/api/v1/comments/${encodeURIComponent(commentId)}/removal`;
}

export function removeModeratedComment(commentId: string, erase: boolean): Promise<ApiResult> {
	return sendConsoleChange('POST', removalPath(commentId), { erase });
}

export function restoreModeratedComment(commentId: string): Promise<ApiResult> {
	return sendConsoleChange('DELETE', removalPath(commentId));
}
