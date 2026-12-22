// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import { describeSettingsFailure } from '#lib/features/account-settings/failures.ts';
import { m } from '#lib/paraglide/messages.js';
import { NOT_FOUND_STATUS } from '../action-outcome.ts';

export function describeCommentListFailure(failure: ApiFailure): string {
	if (failure.kind === 'error' && failure.status === NOT_FOUND_STATUS) {
		return m.console_comments_article_missing();
	}
	return describeSettingsFailure(failure);
}

export function describeCommentModerationFailure(failure: ApiFailure): string {
	if (failure.kind === 'error') {
		switch (failure.code) {
			case 'permission_denied':
				return m.console_comments_denied();
			case 'comment_erased':
				return m.console_comments_erased_already();
			case 'redaction_register_unavailable':
				return m.console_comments_register_unavailable();
		}
		if (failure.status === NOT_FOUND_STATUS) return m.console_comments_missing();
	}
	return describeSettingsFailure(failure);
}
