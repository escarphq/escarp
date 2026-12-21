// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import { describeSettingsFailure } from '#lib/features/account-settings/failures.ts';
import { describeRetryDelay } from '#lib/features/auth/failures.ts';
import { m } from '#lib/paraglide/messages.js';

export interface TranslationFailure {
	message: string;
	listIsStale: boolean;
}

const NOT_FOUND_STATUS = 404;

export function describeTranslationFailure(failure: ApiFailure): TranslationFailure {
	if (failure.kind === 'error') {
		switch (failure.code) {
			case 'language_required':
				return { message: m.language_versions_error_no_language(), listIsStale: false };
			case 'unknown_article':
				return { message: m.language_versions_error_not_found(), listIsStale: false };
			case 'translation_exists':
				return { message: m.language_versions_error_exists(), listIsStale: true };
			case 'translation_groups_differ':
				return { message: m.language_versions_error_groups_differ(), listIsStale: false };
			case 'translation_group_conflict':
				return { message: m.language_versions_error_changed(), listIsStale: true };
			case 'redacted_content':
			case 'invalid_redaction_marker':
				return { message: m.redaction_failed_content(), listIsStale: false };
			case 'redacted_title':
				return { message: m.redaction_failed_title(), listIsStale: false };
			case 'rate_limited':
				return {
					message: m.language_versions_error_rate_limited({
						delay: describeRetryDelay(failure.retryAfterSeconds)
					}),
					listIsStale: false
				};
		}
		if (failure.status === NOT_FOUND_STATUS) {
			return { message: m.language_versions_error_not_found(), listIsStale: false };
		}
	}
	return { message: describeSettingsFailure(failure), listIsStale: false };
}
