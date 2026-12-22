// SPDX-License-Identifier: AGPL-3.0-only

import { validateBiography } from '#lib/features/account-settings/validation.ts';
import { validateUsername } from '#lib/features/auth/validation.ts';
import { m } from '#lib/paraglide/messages.js';

const BOT_USERNAME_SUFFIX = 'bot';
const MAX_SOURCE_URL_LENGTH = 2000;
export const MAX_TOKEN_NAME_LENGTH = 60;
const MAX_REQUEST_REASON_LENGTH = 1000;
const MAX_REQUEST_REASON_LINES = 20;

export function normalizeBotUsername(username: string): string {
	return username.trim().toLowerCase();
}

export function validateBotUsername(username: string): string | null {
	const problem = validateUsername(username);
	if (problem) return problem;
	if (!username.endsWith(BOT_USERNAME_SUFFIX) || username === BOT_USERNAME_SUFFIX) {
		return m.settings_developer_username_suffix();
	}
	return null;
}

export function validateBotDescription(description: string): string | null {
	if (description.trim() === '') return m.settings_developer_description_missing();
	return validateBiography(description);
}

export function normalizeSourceUrl(sourceUrl: string): string | null {
	const trimmed = sourceUrl.trim();
	return trimmed === '' ? null : trimmed;
}

export function validateSourceUrl(sourceUrl: string | null): string | null {
	if (sourceUrl === null) return null;
	if (sourceUrl.length > MAX_SOURCE_URL_LENGTH || !URL.canParse(sourceUrl)) {
		return m.settings_developer_source_url_invalid();
	}
	const url = new URL(sourceUrl);
	if (url.protocol !== 'https:' || url.hostname === '' || url.username || url.password) {
		return m.settings_developer_source_url_invalid();
	}
	return null;
}

export function validateTokenName(name: string): string | null {
	const trimmed = name.trim();
	if (trimmed === '') return m.settings_developer_token_name_missing();
	if ([...trimmed].length > MAX_TOKEN_NAME_LENGTH || /[\r\n]/.test(trimmed)) {
		return m.settings_developer_token_name_invalid();
	}
	return null;
}

export function validateRequestReason(reason: string): string | null {
	const trimmed = reason.trim();
	if (trimmed === '') return m.settings_developer_request_reason_missing();
	if (
		[...trimmed].length > MAX_REQUEST_REASON_LENGTH ||
		trimmed.split(/\r?\n/).length > MAX_REQUEST_REASON_LINES
	) {
		return m.settings_developer_request_reason_too_long({
			count: MAX_REQUEST_REASON_LENGTH,
			lines: MAX_REQUEST_REASON_LINES
		});
	}
	return null;
}
