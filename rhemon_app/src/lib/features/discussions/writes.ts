// SPDX-License-Identifier: AGPL-3.0-only

import { interpretResult, sendApiJson, type ApiPath, type ApiResult } from '#lib/api/client.ts';
import { CSRF_TOKEN_HEADER, loadCsrfToken } from '#lib/features/auth/api.ts';
import { loadComment, readComment, type Comment } from './api.ts';
import { writeCommentBody, type CommentBlock } from './body.ts';
import { describeCommentFailure, type CommentOutcome } from './failures.ts';

const REQUEST_TIMEOUT_MS = 30_000;

type WriteMethod = 'POST' | 'PATCH' | 'DELETE';

export interface NewComment {
	article: string;
	id: string;
	parentId: string | null;
	body: readonly CommentBlock[];
}

export interface CommentEdit {
	id: string;
	version: number;
	body: readonly CommentBlock[];
}

async function sendWrite(
	method: WriteMethod,
	path: ApiPath,
	payload?: unknown
): Promise<CommentOutcome<Extract<ApiResult, { ok: true }>>> {
	const token = await loadCsrfToken(AbortSignal.timeout(REQUEST_TIMEOUT_MS));
	if (!token.ok) return { ok: false, failure: describeCommentFailure(token.failure) };
	const result = await sendApiJson(
		method,
		path,
		payload,
		{ [CSRF_TOKEN_HEADER]: token.token },
		AbortSignal.timeout(REQUEST_TIMEOUT_MS)
	);
	if (!result.ok) return { ok: false, failure: describeCommentFailure(result.failure) };
	return { ok: true, value: result };
}

async function sendCommentWrite(
	method: WriteMethod,
	path: ApiPath,
	payload?: unknown
): Promise<CommentOutcome<Comment>> {
	const sent = await sendWrite(method, path, payload);
	if (!sent.ok) return sent;
	const outcome = interpretResult(sent.value, readComment);
	if (outcome.ok) return outcome;
	return { ok: false, failure: describeCommentFailure(outcome.failure) };
}

function commentPath(commentId: string): ApiPath {
	return `/api/v1/comments/${encodeURIComponent(commentId)}`;
}

export function createComment(comment: NewComment): Promise<CommentOutcome<Comment>> {
	return sendCommentWrite(
		'POST',
		`/api/v1/articles/${encodeURIComponent(comment.article)}/discussion/comments`,
		{ id: comment.id, body: writeCommentBody(comment.body), parent_id: comment.parentId }
	);
}

export function editComment(edit: CommentEdit): Promise<CommentOutcome<Comment>> {
	return sendCommentWrite('PATCH', commentPath(edit.id), {
		body: writeCommentBody(edit.body),
		version: edit.version
	});
}

export async function deleteComment(commentId: string): Promise<CommentOutcome<null>> {
	const sent = await sendWrite('DELETE', commentPath(commentId));
	return sent.ok ? { ok: true, value: null } : sent;
}

async function reloadComment(commentId: string): Promise<CommentOutcome<Comment>> {
	const reloaded = await loadComment(commentId);
	if (reloaded.ok) return reloaded;
	return { ok: false, failure: describeCommentFailure(reloaded.failure) };
}

async function moderate(
	method: 'POST' | 'DELETE',
	commentId: string,
	payload?: unknown
): Promise<CommentOutcome<Comment>> {
	const sent = await sendWrite(method, `${commentPath(commentId)}/removal`, payload);
	if (!sent.ok) return sent;
	const comment = readComment(sent.value.body);
	return comment ? { ok: true, value: comment } : reloadComment(commentId);
}

export function removeComment(commentId: string, erase: boolean): Promise<CommentOutcome<Comment>> {
	return moderate('POST', commentId, { erase });
}

export function restoreComment(commentId: string): Promise<CommentOutcome<Comment>> {
	return moderate('DELETE', commentId);
}
