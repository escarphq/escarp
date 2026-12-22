// SPDX-License-Identifier: AGPL-3.0-only

import { formatRevisionTimestamp } from '#lib/features/articles/format.ts';
import { m } from '#lib/paraglide/messages.js';
import type { Comment } from './api.ts';
import { readPlainText } from './body.ts';
import { shortenText } from './excerpt.ts';

const MAX_LABEL_CHARACTERS = 60;

export function describeThread(comment: Comment): string {
	if (comment.deleted === 'author') return m.discussion_deleted_by_author();
	if (comment.deleted === 'moderator') return m.discussion_removed_by_moderator();
	if (comment.deleted !== null || comment.body === null) return m.discussion_removed();
	const text = shortenText(readPlainText(comment.body), MAX_LABEL_CHARACTERS);
	return text === '' ? formatRevisionTimestamp(comment.createdAt) : text;
}
