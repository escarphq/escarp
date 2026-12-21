// SPDX-License-Identifier: AGPL-3.0-only

import { ACTOR_ID, ARTICLE_ID, ARTICLE_JSON, REVISION_ID } from './changes.ts';

export const COMMENT_ID = '01a28e00-0000-7000-8000-0000000000c1';

export const COMMENT_JSON = {
	id: COMMENT_ID,
	article_id: ARTICLE_ID,
	parent_id: null,
	author: { id: ACTOR_ID, username: 'grace' },
	body: [
		{
			type: 'paragraph',
			content: [
				{ type: 'text', text: 'Which ' },
				{ type: 'text', text: 'source?' }
			]
		},
		{ type: 'list', ordered: false, items: [{ content: [{ type: 'text', text: 'Page 12' }] }] }
	],
	version: 1,
	created_at: '2026-12-21T09:00:00Z',
	edited_at: null,
	deleted: null
};

export const CHANGE_NOTIFICATION = {
	id: 'n-change',
	kind: 'article_changed',
	created_at: '2026-12-21T10:00:00Z',
	read: false,
	article: ARTICLE_JSON,
	actor: { id: ACTOR_ID, username: 'grace' },
	revision: { id: REVISION_ID, summary: 'Add the melting point', summary_redacted: false },
	comment: null
};

export const REPLY_NOTIFICATION = {
	...CHANGE_NOTIFICATION,
	id: 'n-reply',
	kind: 'comment_reply',
	created_at: '2026-12-21T09:00:00Z',
	revision: null,
	comment: COMMENT_JSON
};

export const COMMENT_NOTIFICATION = {
	...REPLY_NOTIFICATION,
	id: 'n-comment',
	kind: 'article_commented',
	created_at: '2026-12-20T09:00:00Z',
	read: true
};
