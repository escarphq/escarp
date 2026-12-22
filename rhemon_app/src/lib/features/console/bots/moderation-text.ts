// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';

export const MAX_MODERATION_TEXT_CHARACTERS = 500;
export const MAX_MODERATION_TEXT_LINES = 10;

export type ModerationTextRead = { ok: true; text: string | null } | { ok: false; error: string };

function normalizeText(input: string): string {
	return input.replaceAll('\r\n', '\n').trim();
}

export function readModerationText(input: string, required: boolean): ModerationTextRead {
	const text = normalizeText(input);
	if (text === '') {
		return required
			? { ok: false, error: m.console_bots_text_missing() }
			: { ok: true, text: null };
	}
	if (Array.from(text).length > MAX_MODERATION_TEXT_CHARACTERS) {
		return {
			ok: false,
			error: m.console_bots_text_too_long({ max: MAX_MODERATION_TEXT_CHARACTERS })
		};
	}
	if (text.split('\n').length > MAX_MODERATION_TEXT_LINES) {
		return {
			ok: false,
			error: m.console_bots_text_too_many_lines({ max: MAX_MODERATION_TEXT_LINES })
		};
	}
	return { ok: true, text };
}
