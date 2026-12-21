// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import type { CommentBlock } from './body.ts';
import {
	createComment,
	deleteComment,
	editComment,
	removeComment,
	restoreComment
} from './writes.ts';

const COMMENT_ID = '01a28e00-0000-7000-8000-0000000000c1';
const PARENT_ID = '01a28e00-0000-7000-8000-0000000000c0';
const CSRF_TOKEN = 'csrf-token-value';
const SESSION_PATH = '/api/v1/auth/session';
const BODY: CommentBlock[] = [{ type: 'paragraph', content: [{ text: 'Hello', marks: [] }] }];
const WIRE_BODY = [{ type: 'paragraph', content: [{ type: 'text', text: 'Hello' }] }];
const NEW_COMMENT = { article: 'granite', id: COMMENT_ID, parentId: null, body: BODY };

function wireComment(overrides: Record<string, unknown> = {}) {
	return {
		id: COMMENT_ID,
		article_id: '01a28e00-0000-7000-8000-000000000001',
		parent_id: null,
		author: { id: '01a28e00-0000-7000-8000-000000000030', username: 'ada' },
		body: WIRE_BODY,
		version: 1,
		created_at: '2026-12-21T10:00:00Z',
		edited_at: null,
		deleted: null,
		...overrides
	};
}

function stubApi(respond: (path: string, init: RequestInit) => Response) {
	const send = vi.fn((path: string, init: RequestInit = {}) => {
		if (path === SESSION_PATH) return Promise.resolve(Response.json({ csrf_token: CSRF_TOKEN }));
		return Promise.resolve(respond(path, init));
	});
	vi.stubGlobal('fetch', send);
	return send;
}

function writeCalls(send: ReturnType<typeof stubApi>): [string, RequestInit][] {
	return send.mock.calls
		.filter(([path]) => path !== SESSION_PATH)
		.map(([path, init]) => [path, init ?? {}]);
}

afterEach(() => vi.unstubAllGlobals());

describe('createComment', () => {
	it('posts the client id, typed body and parent with a fresh CSRF token', async () => {
		const send = stubApi(() =>
			Response.json(wireComment({ parent_id: PARENT_ID }), { status: 201 })
		);

		const result = await createComment({
			...NEW_COMMENT,
			article: 'en:granite',
			parentId: PARENT_ID
		});

		expect(result).toMatchObject({ ok: true, value: { id: COMMENT_ID, parentId: PARENT_ID } });
		const [path, init] = writeCalls(send)[0];
		expect(path).toBe('/api/v1/articles/en%3Agranite/discussion/comments');
		expect(init.method).toBe('POST');
		expect(init.headers).toMatchObject({ 'X-CSRF-Token': CSRF_TOKEN });
		expect(JSON.parse(init.body as string)).toEqual({
			id: COMMENT_ID,
			body: WIRE_BODY,
			parent_id: PARENT_ID
		});
	});

	it('sends the same id again when a retry replays the request', async () => {
		let attempt = 0;
		const send = stubApi(() => {
			attempt += 1;
			return attempt === 1
				? Response.json({ error: { code: 'service_busy' } }, { status: 503 })
				: Response.json(wireComment(), { status: 200 });
		});

		const failed = await createComment(NEW_COMMENT);
		const replayed = await createComment(NEW_COMMENT);

		expect(failed.ok).toBe(false);
		expect(replayed.ok).toBe(true);
		const ids = writeCalls(send).map(
			([, init]) => (JSON.parse(init.body as string) as { id: string }).id
		);
		expect(ids).toEqual([COMMENT_ID, COMMENT_ID]);
	});

	it('maps a documented error without losing its details', async () => {
		stubApi(() =>
			Response.json(
				{ error: { code: 'account_restricted', details: { reason: 'Spam', expires_at: null } } },
				{ status: 403 }
			)
		);

		const result = await createComment(NEW_COMMENT);

		expect(result).toMatchObject({ ok: false, failure: { kind: 'message' } });
		expect(!result.ok && result.failure.message).toContain('Spam');
	});

	it('does not write when no CSRF token can be fetched', async () => {
		const send = vi.fn(() =>
			Promise.resolve(Response.json({ error: { code: 'unauthenticated' } }, { status: 401 }))
		);
		vi.stubGlobal('fetch', send);

		const result = await createComment(NEW_COMMENT);

		expect(result).toMatchObject({ ok: false, failure: { kind: 'session-ended' } });
		expect(send).toHaveBeenCalledTimes(1);
	});

	it('rejects a response that is not a comment', async () => {
		stubApi(() => Response.json({ id: COMMENT_ID }, { status: 201 }));

		expect((await createComment(NEW_COMMENT)).ok).toBe(false);
	});
});

describe('editComment and deleteComment', () => {
	it('patches the body with the version it was based on', async () => {
		const send = stubApi(() => Response.json(wireComment({ version: 2 })));

		const result = await editComment({ id: COMMENT_ID, version: 1, body: BODY });

		expect(result).toMatchObject({ ok: true, value: { version: 2 } });
		const [path, init] = writeCalls(send)[0];
		expect(path).toBe(`/api/v1/comments/${COMMENT_ID}`);
		expect(init.method).toBe('PATCH');
		expect(JSON.parse(init.body as string)).toEqual({ body: WIRE_BODY, version: 1 });
	});

	it('reports a version conflict with the current version', async () => {
		stubApi(() =>
			Response.json(
				{ error: { code: 'comment_conflict', details: { current_version: 3 } } },
				{ status: 409 }
			)
		);

		const result = await editComment({ id: COMMENT_ID, version: 1, body: BODY });

		expect(result).toMatchObject({ ok: false, failure: { kind: 'conflict', currentVersion: 3 } });
	});

	it('deletes without a body', async () => {
		const send = stubApi(() => new Response(null, { status: 204 }));

		const result = await deleteComment(COMMENT_ID);

		expect(result).toEqual({ ok: true, value: null });
		const [, init] = writeCalls(send)[0];
		expect(init.method).toBe('DELETE');
		expect(init.body).toBeUndefined();
	});
});

describe('moderation', () => {
	it('removes with the erase flag', async () => {
		const send = stubApi(() => Response.json(wireComment({ deleted: 'moderator', body: null })));

		const result = await removeComment(COMMENT_ID, true);

		expect(result).toMatchObject({ ok: true, value: { deleted: 'moderator' } });
		const [path, init] = writeCalls(send)[0];
		expect(path).toBe(`/api/v1/comments/${COMMENT_ID}/removal`);
		expect(init.method).toBe('POST');
		expect(JSON.parse(init.body as string)).toEqual({ erase: true });
	});

	it('restores through the removal resource and reloads when the response has no comment', async () => {
		const send = stubApi((_, init) =>
			init.method === 'DELETE' ? new Response(null, { status: 204 }) : Response.json(wireComment())
		);

		const result = await restoreComment(COMMENT_ID);

		expect(result).toMatchObject({ ok: true, value: { id: COMMENT_ID, deleted: null } });
		expect(send.mock.calls.map(([path]) => path)).toEqual([
			SESSION_PATH,
			`/api/v1/comments/${COMMENT_ID}/removal`,
			`/api/v1/comments/${COMMENT_ID}`
		]);
	});

	it('names a missing permission', async () => {
		stubApi(() => Response.json({ error: { code: 'permission_denied' } }, { status: 403 }));

		const result = await removeComment(COMMENT_ID, false);

		expect(!result.ok && result.failure.message).toContain('not allowed');
	});
});
