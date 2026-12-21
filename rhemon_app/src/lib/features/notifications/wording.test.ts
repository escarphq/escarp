// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { NotificationKind } from './api.ts';
import { describeNotification, formatUnreadCount, shortenText } from './wording.ts';

const ACTOR = { id: 'a', username: 'grace' };

describe('describeNotification', () => {
	it.each<[NotificationKind, string, string]>([
		[
			'comment_reply',
			'grace replied to your comment on Granite.',
			'Your comment on Granite has a new reply.'
		],
		['article_changed', 'grace changed Granite.', 'Granite was changed.'],
		['article_commented', 'grace commented on Granite.', 'There is a new comment on Granite.'],
		['other', 'There is news about Granite.', 'There is news about Granite.']
	])('names what happened for %s with and without an actor', (kind, named, unnamed) => {
		expect(describeNotification({ kind, actor: ACTOR })('grace', 'Granite')).toBe(named);
		expect(describeNotification({ kind, actor: null })('', 'Granite')).toBe(unnamed);
	});
});

describe('shortenText', () => {
	it('joins lines and keeps short text', () => {
		expect(shortenText(' Which\n\n source? ')).toBe('Which source?');
	});

	it('cuts long text between words', () => {
		const shortened = shortenText('granite '.repeat(60));

		expect(shortened).toMatch(/^(granite )+…$/);
		expect(shortened.length).toBeLessThanOrEqual(202);
	});

	it('never splits a character of a long word', () => {
		expect(shortenText('🪨'.repeat(300))).toBe(`${'🪨'.repeat(200)} …`);
	});
});

describe('formatUnreadCount', () => {
	it('marks a capped count', () => {
		expect(formatUnreadCount({ unread: 7, capped: false })).toBe('7');
		expect(formatUnreadCount({ unread: 99, capped: false })).toBe('99');
		expect(formatUnreadCount({ unread: 99, capped: true })).toBe('99+');
	});
});
