// SPDX-License-Identifier: AGPL-3.0-only

import { localizedNumberFormat } from '#lib/i18n/formatting.ts';
import { m } from '#lib/paraglide/messages.js';
import type { AccountNotification, UnreadCount } from './api.ts';

const MAX_EXCERPT_CHARACTERS = 200;

const countFormat = localizedNumberFormat();

type Sentence = (actor: string, article: string) => string;

export function describeNotification(
	notification: Pick<AccountNotification, 'kind' | 'actor'>
): Sentence {
	const hasActor = notification.actor !== null;
	switch (notification.kind) {
		case 'comment_reply':
			return (actor, article) =>
				hasActor
					? m.notifications_comment_reply({ actor, article })
					: m.notifications_comment_reply_unknown({ article });
		case 'article_changed':
			return (actor, article) =>
				hasActor
					? m.notifications_article_changed({ actor, article })
					: m.notifications_article_changed_unknown({ article });
		case 'article_commented':
			return (actor, article) =>
				hasActor
					? m.notifications_article_commented({ actor, article })
					: m.notifications_article_commented_unknown({ article });
		case 'other':
			return (_, article) => m.notifications_other({ article });
	}
}

export function shortenText(text: string): string {
	const plain = text.replace(/\s+/gu, ' ').trim();
	const characters = [...plain];
	if (characters.length <= MAX_EXCERPT_CHARACTERS) return plain;
	const start = characters.slice(0, MAX_EXCERPT_CHARACTERS).join('');
	return `${start.replace(/\s\S*$/u, '')} …`;
}

export function formatUnreadCount({ unread, capped }: UnreadCount): string {
	const count = countFormat().format(unread);
	return capped ? `${count}+` : count;
}
