// SPDX-License-Identifier: AGPL-3.0-only

import {
	getApiJson,
	interpretResult,
	isRecord,
	readAll,
	type ApiFetch,
	type ApiOutcome,
	type ApiPath
} from '#lib/api/client.ts';
import {
	loadResource,
	readNextCursor,
	readString,
	type ArticleLoad
} from '#lib/features/articles/api.ts';
import { readCommentBody, type CommentBlock } from './body.ts';

export const DISCUSSION_PAGE_SIZE = 25;
export const REPLY_PAGE_SIZE = 20;

export type CommentRemoval = 'author' | 'moderator' | 'other';

export interface CommentAuthor {
	id: string;
	username: string;
}

export interface Comment {
	id: string;
	articleId: string;
	parentId: string | null;
	author: CommentAuthor | null;
	body: CommentBlock[] | null;
	unsupported: boolean;
	version: number;
	createdAt: string;
	editedAt: string | null;
	deleted: CommentRemoval | null;
}

export interface Thread {
	comment: Comment;
	replyCount: number;
	replies: Comment[];
	repliesNextCursor: string | null;
}

export interface DiscussionPage {
	articleId: string | null;
	threads: Thread[];
	nextCursor: string | null;
}

export interface ReplyPage {
	replies: Comment[];
	nextCursor: string | null;
}

function readAuthor(value: unknown): CommentAuthor | null | undefined {
	if (value === null) return null;
	if (!isRecord(value)) return undefined;
	const id = readString(value.id);
	const username = readString(value.username)?.trim();
	return id === null || !username ? undefined : { id, username };
}

function readRemoval(value: unknown): CommentRemoval | null | undefined {
	if (value === null || value === undefined) return null;
	if (value === 'author' || value === 'moderator') return value;
	return typeof value === 'string' ? 'other' : undefined;
}

function readTimestamp(value: unknown): string | null {
	const text = readString(value);
	return text !== null && !Number.isNaN(Date.parse(text)) ? text : null;
}

export function readComment(value: unknown): Comment | null {
	if (!isRecord(value)) return null;
	const id = readString(value.id);
	const articleId = readString(value.article_id);
	const rawParentId = value.parent_id ?? null;
	const parentId = rawParentId === null ? null : readString(rawParentId);
	const rawEditedAt = value.edited_at ?? null;
	const editedAt = rawEditedAt === null ? null : readTimestamp(rawEditedAt);
	const author = readAuthor(value.author);
	const deleted = readRemoval(value.deleted);
	const createdAt = readTimestamp(value.created_at);
	const version = value.version;
	if (id === null || articleId === null || createdAt === null) return null;
	if ((rawParentId !== null && parentId === null) || (rawEditedAt !== null && editedAt === null)) {
		return null;
	}
	if (author === undefined || deleted === undefined) return null;
	if (typeof version !== 'number' || !Number.isInteger(version) || version < 0) return null;
	const base = { id, articleId, parentId, version, createdAt, editedAt, deleted };
	if (deleted !== null) return { ...base, author: null, body: null, unsupported: false };
	const body = readCommentBody(value.body);
	if (body === null) return null;
	return { ...base, author, body: body.blocks, unsupported: body.unsupported };
}

function readThread(value: unknown): Thread | null {
	if (!isRecord(value)) return null;
	const comment = readComment(value);
	const replies = readAll(value.replies ?? [], readComment);
	const repliesNextCursor = readNextCursor(value.replies_next_cursor ?? null);
	const replyCount = value.reply_count;
	if (comment === null || replies === null || repliesNextCursor === undefined) return null;
	if (typeof replyCount !== 'number' || !Number.isInteger(replyCount) || replyCount < 0) {
		return null;
	}
	return { comment, replyCount, replies, repliesNextCursor };
}

function readArticleId(body: Record<string, unknown>): string | null {
	return isRecord(body.article) ? readString(body.article.id) : null;
}

export function readDiscussionPage(body: unknown): DiscussionPage | null {
	if (!isRecord(body)) return null;
	const threads = readAll(body.comments, readThread);
	const nextCursor = readNextCursor(body.next_cursor);
	if (threads === null || nextCursor === undefined) return null;
	return { articleId: readArticleId(body), threads, nextCursor };
}

export function readReplyPage(body: unknown): ReplyPage | null {
	if (!isRecord(body)) return null;
	const replies = readAll(body.comments, readComment);
	const nextCursor = readNextCursor(body.next_cursor);
	return replies === null || nextCursor === undefined ? null : { replies, nextCursor };
}

function pageQuery(limit: number, cursor: string | null): string {
	const query = new URLSearchParams({ limit: String(limit) });
	if (cursor !== null) query.set('cursor', cursor);
	return query.toString();
}

export function loadDiscussionPage(
	fetch: ApiFetch,
	article: string,
	cursor: string | null
): Promise<ArticleLoad<DiscussionPage>> {
	return loadResource(
		fetch,
		`/api/v1/articles/${encodeURIComponent(article)}/discussion?${pageQuery(DISCUSSION_PAGE_SIZE, cursor)}`,
		readDiscussionPage,
		'no-cache'
	);
}

function commentPath(commentId: string): ApiPath {
	return `/api/v1/comments/${encodeURIComponent(commentId)}`;
}

export async function loadComment(commentId: string): Promise<ApiOutcome<Comment>> {
	return interpretResult(await getApiJson(commentPath(commentId)), readComment);
}

export async function loadReplies(
	commentId: string,
	cursor: string | null
): Promise<ApiOutcome<ReplyPage>> {
	const path: ApiPath = `${commentPath(commentId)}/replies?${pageQuery(REPLY_PAGE_SIZE, cursor)}`;
	return interpretResult(await getApiJson(path), readReplyPage);
}

export async function loadRemovedBody(commentId: string): Promise<ApiOutcome<CommentBlock[]>> {
	return interpretResult(await getApiJson(`${commentPath(commentId)}/moderation`), readRemovedBody);
}

export function readRemovedBody(body: unknown): CommentBlock[] | null {
	if (!isRecord(body)) return null;
	if (body.body === null) return [];
	return readCommentBody(body.body)?.blocks ?? null;
}
