// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import { ACTION_DONE, failAction, type ActionOutcome } from '../action-outcome.ts';
import { removeModeratedComment, restoreModeratedComment, type ModeratedComment } from './api.ts';
import { describeCommentModerationFailure } from './failures.ts';

export type CommentAction = 'remove' | 'erase' | 'restore';

export interface CommentActionText {
	title: string;
	description: string;
	confirmLabel: string;
	done: string;
}

export function describeCommentAction(action: CommentAction, erase: boolean): CommentActionText {
	switch (action) {
		case 'remove':
			return {
				title: m.console_comments_remove_title(),
				description: m.console_comments_remove_text(),
				confirmLabel: erase
					? m.console_comments_remove_erase_confirm()
					: m.console_comments_remove_confirm(),
				done: m.console_comments_removed_message()
			};
		case 'erase':
			return {
				title: m.console_comments_erase_title(),
				description: m.console_comments_erase_text(),
				confirmLabel: m.console_comments_erase_confirm(),
				done: m.console_comments_erased_message()
			};
		case 'restore':
			return {
				title: m.console_comments_restore_title(),
				description: m.console_comments_restore_text(),
				confirmLabel: m.console_comments_restore(),
				done: m.console_comments_restored_message()
			};
	}
}

export async function runCommentAction(
	action: CommentAction,
	comment: ModeratedComment,
	erase: boolean
): Promise<ActionOutcome> {
	const result =
		action === 'restore'
			? await restoreModeratedComment(comment.id)
			: await removeModeratedComment(comment.id, action === 'erase' || erase);
	return result.ok
		? ACTION_DONE
		: failAction(result.failure, describeCommentModerationFailure(result.failure));
}
