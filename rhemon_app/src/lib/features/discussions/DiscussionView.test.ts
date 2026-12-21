// SPDX-License-Identifier: AGPL-3.0-only

import { render } from 'svelte/server';
import { describe, expect, it } from 'vitest';
import DiscussionHost from '#lib/testing/DiscussionHost.svelte';
import { readRenderedMarkup } from '#lib/testing/rendered-text.ts';
import type { Comment, DiscussionPage, Thread } from './api.ts';

const ADDRESS = { language: 'en', slug: 'granite' };
const ORIGIN = 'https://rhemon.example';

function comment(id: string, overrides: Partial<Comment> = {}): Comment {
	return {
		id,
		articleId: '01a28e00-0000-7000-8000-000000000001',
		parentId: null,
		author: { id: '01a28e00-0000-7000-8000-000000000030', username: 'ada' },
		body: [{ type: 'paragraph', content: [{ text: `Text of ${id}`, marks: [] }] }],
		unsupported: false,
		version: 1,
		createdAt: '2026-12-21T10:00:00Z',
		editedAt: null,
		deleted: null,
		...overrides
	};
}

function thread(root: Comment, replies: Comment[] = [], overrides: Partial<Thread> = {}): Thread {
	return {
		comment: root,
		replyCount: replies.length,
		replies,
		repliesNextCursor: null,
		...overrides
	};
}

function renderPage(threads: Thread[], nextCursor: string | null = null, isFirstPage = true) {
	const page: DiscussionPage = { articleId: null, threads, nextCursor };
	const { body } = render(DiscussionHost, {
		props: { page, address: ADDRESS, reference: 'en:granite', origin: ORIGIN, isFirstPage }
	});
	return readRenderedMarkup(body);
}

describe('discussion rendering on the server', () => {
	it('shows comments in the given order with a linked author and a permalink', () => {
		const html = renderPage([thread(comment('newer')), thread(comment('older'))]);

		expect(html.indexOf('Text of newer')).toBeLessThan(html.indexOf('Text of older'));
		expect(html).toMatch(/<a href="[^"]*\/@ada"[^>]*>ada<\/a>/);
		expect(html).toContain('href="#comment-newer"');
		expect(html).toContain('id="comment-newer"');
		expect(html).toContain('December 21, 2026, 10:00 UTC');
	});

	it('names the edit time', () => {
		const html = renderPage([thread(comment('a', { editedAt: '2026-12-21T11:30:00Z' }))]);

		expect(html).toMatch(/Edited\s*<time datetime="2026-12-21T11:30:00Z">/);
	});

	it('shows neutral text for a deleted account and no author link', () => {
		const html = renderPage([thread(comment('a', { author: null }))]);

		expect(html).toContain('Former account');
		expect(html).not.toContain('/@');
	});

	it('shows neutral placeholders and keeps the replies of a removed comment', () => {
		const deleted = comment('gone', { deleted: 'author', body: null, author: null });
		const removed = comment('hidden', { deleted: 'moderator', body: null, author: null });
		const reply = comment('reply', { parentId: 'gone' });

		const html = renderPage([thread(deleted, [reply]), thread(removed)]);

		expect(html).toContain('Comment deleted');
		expect(html).toContain('Comment removed by moderation');
		expect(html).toContain('Text of reply');
		expect(html).not.toContain('Text of gone');
		expect(html).not.toContain('Text of hidden');
	});

	it('does not offer to edit, delete or reply without a session', () => {
		const html = renderPage([thread(comment('a'))]);

		expect(html).not.toContain('>Edit<');
		expect(html).not.toContain('>Delete<');
		expect(html).not.toContain('>Reply<');
		expect(html).toContain('>Report<');
	});

	it('points the report link at the comment', () => {
		const html = renderPage([thread(comment('01a28e00-0000-7000-8000-0000000000c1'))]);

		const link = /href="([^"]*\/report\?[^"]*)"/.exec(html)?.[1].replaceAll('&amp;', '&') ?? '';
		const query = new URL(link, ORIGIN).searchParams;
		expect(query.get('target')).toBe('comment:01a28e00-0000-7000-8000-0000000000c1');
		expect(query.get('address')).toBe(
			`${ORIGIN}/articles/en/granite/discussion#comment-01a28e00-0000-7000-8000-0000000000c1`
		);
	});

	it('offers further replies only while a cursor exists', () => {
		const withMore = thread(comment('a'), [comment('r1')], {
			replyCount: 3,
			repliesNextCursor: 'c'
		});
		const complete = thread(comment('b'), [comment('r2')]);

		expect(renderPage([withMore])).toContain('Show 2 more replies');
		expect(renderPage([complete])).not.toContain('more repl');
	});

	it('links to older and newest pages', () => {
		const older = renderPage([thread(comment('a'))], 'next-cursor');
		const later = renderPage([thread(comment('a'))], null, false);

		expect(older).toContain('/articles/en/granite/discussion?cursor=next-cursor');
		expect(older).toContain('Older comments');
		expect(later).toContain('href="/articles/en/granite/discussion"');
		expect(later).toContain('Newest comments');
	});

	it('says so when nobody has commented yet', () => {
		expect(renderPage([])).toContain('No comments yet');
	});

	it('renders hostile text and links without script or javascript addresses', () => {
		const hostile = comment('a', {
			body: [
				{
					type: 'paragraph',
					content: [
						{ text: '<script>alert(1)</script>', marks: [] },
						{ text: 'bad', marks: [{ type: 'link', href: 'javascript:alert(1)' }] },
						{ text: 'good', marks: [{ type: 'link', href: 'https://example.org' }] }
					]
				}
			]
		});

		const html = renderPage([thread(hostile)]);

		expect(html).not.toContain('<script');
		expect(html).not.toContain('javascript:');
		expect(html).toContain('rel="nofollow ugc noopener"');
	});
});
