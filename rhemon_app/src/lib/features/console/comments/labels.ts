// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import type { CommentState, ModeratedComment } from './api.ts';

const STATE_LABELS: Record<CommentState, () => string> = {
	visible: m.console_comments_state_visible,
	removed: m.console_comments_state_removed,
	erased: m.console_comments_state_erased
};

export function describeCommentState(state: CommentState): string {
	return STATE_LABELS[state]();
}

export function describeCommentDeletion(comment: ModeratedComment): string | null {
	switch (comment.deleted) {
		case 'author':
			return m.console_comments_deleted_author();
		case 'moderator':
			return m.console_comments_deleted_moderator();
		case 'other':
			return m.console_comments_deleted_other();
		case null:
			return null;
	}
}

export function canRestoreComment(comment: ModeratedComment): boolean {
	return comment.state === 'removed' && comment.deleted === 'moderator';
}

export function canEraseComment(comment: ModeratedComment): boolean {
	return comment.state === 'removed';
}

export function canShowRemovedText(comment: ModeratedComment): boolean {
	return comment.state === 'removed' && comment.deleted === 'moderator';
}
