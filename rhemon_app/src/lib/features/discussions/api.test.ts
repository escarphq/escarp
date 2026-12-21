// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import {
	loadComment,
	loadDiscussionPage,
	loadRemovedBody,
	loadReplies,
	readComment,
	readDiscussionPage,
	readRemovedBody,
	readReplyPage
} from './api.ts';

const ARTICLE_ID = '01a28e00-0000-7000-8000-000000000001';
const COMMENT_ID = '01a28e00-0000-7000-8000-0000000000c1';
const REPLY_ID = '01a28e00-0000-7000-8000-0000000000c2';
const BODY = [{ type: 'paragraph', content: [{ type: 'text', text: 'Hello' }] }];

function wireComment(overrides: Record<string, unknown> = {}) {
	return {
		id: COMMENT_ID,
		article_id: ARTICLE_ID,
		parent_id: null,
		author: { id: '01a28e00-0000-7000-8000-000000000030', username: 'ada' },
		body: BODY,
		version: 1,
		created_at: '2026-12-21T10:00:00Z',
		edited_at: null,
		deleted: null,
		...overrides
	};
}

afterEach(() => vi.unstubAllGlobals());

describe('readComment', () => {
	it('reads a live comment', () => {
		expect(readComment(wireComment({ edited_at: '2026-12-21T11:00:00Z' }))).toEqual({
			id: COMMENT_ID,
			articleId: ARTICLE_ID,
			parentId: null,
			author: { id: '01a28e00-0000-7000-8000-000000000030', username: 'ada' },
			body: [{ type: 'paragraph', content: [{ text: 'Hello', marks: [] }] }],
			unsupported: false,
			version: 1,
			createdAt: '2026-12-21T10:00:00Z',
			editedAt: '2026-12-21T11:00:00Z',
			deleted: null
		});
	});

	it('reads a comment whose author account is gone', () => {
		expect(readComment(wireComment({ author: null }))?.author).toBeNull();
	});

	it.each(['author', 'moderator'] as const)(
		'drops body and author of a comment removed by %s',
		(by) => {
			const comment = readComment(wireComment({ deleted: by }));

			expect(comment).toMatchObject({ deleted: by, body: null, author: null });
		}
	);

	it('shows the text of a removed comment only through the moderation endpoint', () => {
		expect(readComment(wireComment({ deleted: 'moderator', body: null }))?.body).toBeNull();
		expect(readComment(wireComment({ deleted: 'moderator' }))?.body).toBeNull();
	});

	it('tolerates an unknown removal kind', () => {
		expect(readComment(wireComment({ deleted: 'automation', body: null }))?.deleted).toBe('other');
	});

	it.each([
		['a missing id', { id: undefined }],
		['a live comment without body', { body: null }],
		['a malformed body', { body: 'text' }],
		['a malformed author', { author: { id: 5 } }],
		['an invalid creation time', { created_at: 'yesterday' }],
		['a negative version', { version: -1 }],
		['a fractional version', { version: 1.5 }],
		['a malformed parent', { parent_id: 7 }],
		['a malformed edit time', { edited_at: 'soon' }]
	])('rejects %s', (_, overrides) => {
		expect(readComment(wireComment(overrides))).toBeNull();
	});

	it('flags content the page cannot edit', () => {
		const body = [{ type: 'table', rows: [] }, ...BODY];

		expect(readComment(wireComment({ body }))).toMatchObject({ unsupported: true });
	});
});

describe('readDiscussionPage', () => {
	const thread = {
		...wireComment(),
		reply_count: 3,
		replies: [wireComment({ id: REPLY_ID, parent_id: COMMENT_ID })],
		replies_next_cursor: 'next-replies'
	};

	it('reads threads with replies and cursors', () => {
		const page = readDiscussionPage({
			article: { id: ARTICLE_ID },
			comments: [thread],
			next_cursor: 'next-page'
		});

		expect(page?.articleId).toBe(ARTICLE_ID);
		expect(page?.nextCursor).toBe('next-page');
		expect(page?.threads[0]).toMatchObject({ replyCount: 3, repliesNextCursor: 'next-replies' });
		expect(page?.threads[0].replies.map((reply) => reply.id)).toEqual([REPLY_ID]);
	});

	it('reads an empty discussion', () => {
		const page = readDiscussionPage({
			article: { id: ARTICLE_ID, language: 'en', slug: 'granite' },
			comments: [],
			next_cursor: null
		});

		expect(page).toEqual({ articleId: ARTICLE_ID, threads: [], nextCursor: null });
	});

	it('reads a thread without replies', () => {
		const page = readDiscussionPage({
			comments: [{ ...wireComment(), reply_count: 0 }],
			next_cursor: null
		});

		expect(page?.threads[0]).toMatchObject({ replies: [], repliesNextCursor: null });
	});

	it.each([
		['a body that is not an object', 'x'],
		['comments that are not a list', { comments: {}, next_cursor: null }],
		['a missing cursor', { comments: [] }],
		['a thread without reply count', { comments: [wireComment()], next_cursor: null }],
		['a malformed reply', { comments: [{ ...thread, replies: [{ id: 1 }] }], next_cursor: null }]
	])('rejects %s', (_, body) => {
		expect(readDiscussionPage(body)).toBeNull();
	});
});

describe('readReplyPage and readRemovedBody', () => {
	it('reads a page of replies', () => {
		const page = readReplyPage({
			comments: [wireComment({ id: REPLY_ID, parent_id: COMMENT_ID })],
			next_cursor: null
		});

		expect(page?.replies).toHaveLength(1);
		expect(page?.nextCursor).toBeNull();
	});

	it('rejects a page of replies without a cursor', () => {
		expect(readReplyPage({ comments: [] })).toBeNull();
	});

	it('reads the stored text of a removed comment', () => {
		expect(readRemovedBody(wireComment({ deleted: 'moderator' }))).toEqual([
			{ type: 'paragraph', content: [{ text: 'Hello', marks: [] }] }
		]);
	});

	it('reads an erased text as empty', () => {
		expect(readRemovedBody(wireComment({ deleted: 'moderator', body: null }))).toEqual([]);
	});

	it.each([null, {}, { body: 'text' }])('rejects %j as a removed comment', (body) => {
		expect(readRemovedBody(body)).toBeNull();
	});
});

describe('loaders', () => {
	it('loads a discussion page publicly with the reference, limit and cursor', async () => {
		const fetch = vi.fn<typeof globalThis.fetch>(() =>
			Promise.resolve(Response.json({ comments: [], next_cursor: null }))
		);

		const result = await loadDiscussionPage(fetch, 'en:granite', 'abc');

		expect(result).toEqual({
			ok: true,
			value: { articleId: null, threads: [], nextCursor: null }
		});
		const [path, init] = fetch.mock.calls[0];
		expect(path).toBe('/api/v1/articles/en%3Agranite/discussion?limit=25&cursor=abc');
		expect(init).toMatchObject({ method: 'GET', credentials: 'omit', cache: 'no-cache' });
	});

	it('maps a missing article to not found and other failures to unavailable', async () => {
		const missing = vi.fn<typeof globalThis.fetch>(() =>
			Promise.resolve(Response.json({ error: { code: 'not_found' } }, { status: 404 }))
		);
		const broken = vi.fn<typeof globalThis.fetch>(() =>
			Promise.resolve(Response.json({ error: { code: 'x' } }, { status: 503 }))
		);

		expect(await loadDiscussionPage(missing, 'granite', null)).toEqual({
			ok: false,
			failure: 'not-found'
		});
		expect(await loadDiscussionPage(broken, 'granite', null)).toEqual({
			ok: false,
			failure: 'unavailable'
		});
	});

	it('loads a single comment, replies and the removed body from their endpoints', async () => {
		const fetch = vi.fn<typeof globalThis.fetch>((path) =>
			Promise.resolve(
				Response.json(
					(path as string).includes('/replies')
						? { comments: [], next_cursor: null }
						: wireComment()
				)
			)
		);
		vi.stubGlobal('fetch', fetch);

		expect((await loadComment(COMMENT_ID)).ok).toBe(true);
		expect((await loadReplies(COMMENT_ID, 'c1')).ok).toBe(true);
		expect((await loadRemovedBody(COMMENT_ID)).ok).toBe(true);

		expect(fetch.mock.calls.map(([path]) => path)).toEqual([
			`/api/v1/comments/${COMMENT_ID}`,
			`/api/v1/comments/${COMMENT_ID}/replies?limit=20&cursor=c1`,
			`/api/v1/comments/${COMMENT_ID}/moderation`
		]);
	});
});
