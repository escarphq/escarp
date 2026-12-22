// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { Comment } from './api.ts';
import { describeThread } from './outline.ts';

function createComment(text: string, overrides: Partial<Comment> = {}): Comment {
	return {
		id: 'a',
		articleId: 'article',
		parentId: null,
		author: null,
		body: [{ type: 'paragraph', content: [{ text, marks: [] }] }],
		unsupported: false,
		version: 1,
		createdAt: '2026-12-21T10:00:00Z',
		editedAt: null,
		deleted: null,
		...overrides
	};
}

describe('describeThread', () => {
	it('uses the first words of the first comment', () => {
		expect(describeThread(createComment('Which source?'))).toBe('Which source?');
		expect(describeThread(createComment('granite '.repeat(20)))).toMatch(/^(granite )+…$/);
	});

	it('never shows the text of a deleted or removed comment', () => {
		expect(describeThread(createComment('Secret', { deleted: 'author' }))).toBe('Comment deleted');
		expect(describeThread(createComment('Secret', { deleted: 'moderator' }))).toBe(
			'Comment removed by moderation'
		);
		expect(describeThread(createComment('Secret', { deleted: 'other' }))).toBe('Comment removed');
	});

	it('falls back to the time when nothing can be shown', () => {
		expect(describeThread(createComment('', { unsupported: true }))).toBe(
			'December 21, 2026, 10:00 UTC'
		);
	});
});
