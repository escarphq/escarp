// SPDX-License-Identifier: AGPL-3.0-only

import { validateDisplayName } from '#lib/features/auth/validation.ts';

export const BIOGRAPHY_MAX_LENGTH = 500;
export const BIOGRAPHY_MAX_LINES = 10;

export function countGraphemes(text: string): number {
	const segments = new Intl.Segmenter(undefined, { granularity: 'grapheme' }).segment(text);
	return [...segments].length;
}

export function validateRequiredDisplayName(displayName: string): string | null {
	if (displayName.trim().length === 0) return 'Enter a display name.';
	return validateDisplayName(displayName);
}

export function validateBiography(biography: string): string | null {
	const trimmed = biography.trim();
	if (countGraphemes(trimmed) > BIOGRAPHY_MAX_LENGTH) {
		return `Use at most ${BIOGRAPHY_MAX_LENGTH} characters.`;
	}
	if (trimmed.split(/\r?\n/).length > BIOGRAPHY_MAX_LINES) {
		return `Use at most ${BIOGRAPHY_MAX_LINES} lines.`;
	}
	return null;
}
