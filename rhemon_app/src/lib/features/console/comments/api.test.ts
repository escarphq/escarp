// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { createCommentQuery, readModeratedComment } from './api.ts';
import { readArticleInput } from './filter.ts';

const listed = {
	id: 'c1',
	article: {
		id: 'a1',
		language: 'en',
		slug: 'ada',
		title: 'Ada Lovelace',
		title_redacted: false,
		text_kind: 'encyclopedic'
	},
	parent_id: null,
	author: { id: 'u1', username: 'mallory' },
	created_at: '2026-12-20T10:00:00Z',
	edited_at: null,
	state: 'visible',
	deleted: null,
	deleted_at: null,
	excerpt: 'Hello there',
	excerpt_truncated: false
};

describe('readModeratedComment', () => {
	it('reads a visible comment with its excerpt', () => {
		expect(readModeratedComment(listed)).toEqual({
			id: 'c1',
			article: {
				id: 'a1',
				language: 'en',
				slug: 'ada',
				title: 'Ada Lovelace',
				titleRedacted: false
			},
			parentId: null,
			author: { id: 'u1', username: 'mallory' },
			createdAt: '2026-12-20T10:00:00Z',
			editedAt: null,
			state: 'visible',
			deleted: null,
			deletedAt: null,
			excerpt: 'Hello there',
			excerptTruncated: false
		});
	});

	it('never keeps an excerpt of a removed comment or a redacted title', () => {
		const removed = readModeratedComment({
			...listed,
			state: 'removed',
			deleted: 'moderator',
			deleted_at: '2026-12-21T10:00:00Z',
			excerpt: 'Leaked text',
			excerpt_truncated: true,
			article: { ...listed.article, title: 'Secret', title_redacted: true }
		});
		expect(removed).toMatchObject({
			excerpt: null,
			excerptTruncated: false,
			deleted: 'moderator',
			article: { title: '', titleRedacted: true }
		});
	});

	it('keeps unknown deletion kinds and rejects unknown states', () => {
		expect(readModeratedComment({ ...listed, deleted: 'system' })?.deleted).toBe('other');
		expect(readModeratedComment({ ...listed, state: 'hidden' })).toBeNull();
		expect(readModeratedComment({ ...listed, author: null })).toBeNull();
	});
});

describe('createCommentQuery', () => {
	it('adds only the filters that are set', () => {
		expect(createCommentQuery({ article: null, state: null, author: null }, null)).toBe('limit=25');
		expect(
			createCommentQuery(
				{ article: 'en:ada', state: 'removed', author: { id: 'u1', username: 'mallory' } },
				'next'
			)
		).toBe('limit=25&article=en%3Aada&state=removed&author=u1&cursor=next');
	});
});

describe('readArticleInput', () => {
	it('accepts article links and addresses and leaves an empty filter unset', () => {
		expect(readArticleInput('  ')).toEqual({ ok: true, article: null });
		expect(readArticleInput('/articles/en/ada')).toEqual({ ok: true, article: 'en:ada' });
		expect(readArticleInput('en:ada')).toEqual({ ok: true, article: 'en:ada' });
		expect(readArticleInput('/help/x').ok).toBe(false);
	});
});
