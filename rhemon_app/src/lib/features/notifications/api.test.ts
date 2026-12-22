// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { REVISION_ID } from '#lib/testing/changes.ts';
import { CHANGE_NOTIFICATION, COMMENT_ID, REPLY_NOTIFICATION } from '#lib/testing/notifications.ts';
import { readNotification, readUnreadCount } from './api.ts';

describe('readNotification', () => {
	it('reads whether the actor is a bot and treats other values as a user', () => {
		const kindOf = (kind: unknown) =>
			readNotification({ ...CHANGE_NOTIFICATION, actor: { ...CHANGE_NOTIFICATION.actor, kind } })
				?.actor?.kind;

		expect([kindOf('bot'), kindOf('robot'), kindOf(undefined)]).toEqual(['bot', 'user', 'user']);
	});

	it('reads a new version of an article', () => {
		expect(readNotification(CHANGE_NOTIFICATION)).toMatchObject({
			id: 'n-change',
			kind: 'article_changed',
			read: false,
			article: { slug: 'granite', title: 'Granite' },
			actor: { username: 'grace', kind: 'user' },
			revision: { id: REVISION_ID, summary: 'Add the melting point', summaryRedacted: false },
			comment: null
		});
	});

	it('reads the comment of a reply', () => {
		expect(readNotification(REPLY_NOTIFICATION)).toMatchObject({
			kind: 'comment_reply',
			revision: null,
			comment: { id: COMMENT_ID, author: { username: 'grace' } }
		});
	});

	it('keeps unknown kinds as a general notification', () => {
		const notification = { ...CHANGE_NOTIFICATION, kind: 'article_protected', revision: undefined };

		expect(readNotification(notification)).toMatchObject({ kind: 'other', revision: null });
	});

	it('keeps a removed summary and a missing actor recognizable', () => {
		const revision = { id: REVISION_ID, summary: null, summary_redacted: true };

		expect(readNotification({ ...CHANGE_NOTIFICATION, actor: null, revision })).toMatchObject({
			actor: null,
			revision: { summary: '', summaryRedacted: true }
		});
	});

	it.each([
		null,
		{ ...CHANGE_NOTIFICATION, id: 1 },
		{ ...CHANGE_NOTIFICATION, read: undefined },
		{ ...CHANGE_NOTIFICATION, created_at: 'today' },
		{ ...CHANGE_NOTIFICATION, article: null }
	])('rejects %j', (value) => {
		expect(readNotification(value)).toBeNull();
	});
});

describe('readUnreadCount', () => {
	it('reads the count and its cap', () => {
		expect(readUnreadCount({ unread: 99, capped: true })).toEqual({ unread: 99, capped: true });
	});

	it.each([{ unread: -1, capped: false }, { unread: 1.5, capped: false }, { unread: 1 }, null])(
		'rejects %j',
		(body) => {
			expect(readUnreadCount(body)).toBeNull();
		}
	);
});
