// SPDX-License-Identifier: AGPL-3.0-only

export const USERNAME_MIN_LENGTH = 3;
export const USERNAME_MAX_LENGTH = 32;
export const DISPLAY_NAME_MAX_LENGTH = 64;
export const PASSWORD_MIN_LENGTH = 15;
export const PASSWORD_MAX_LENGTH = 128;

const USERNAME_CHARACTERS = /^[A-Za-z0-9_.]*$/;
const EMAIL_ADDRESS_SHAPE = /^[^\s@]+@[^\s@.]+(\.[^\s@.]+)+$/;

export const USERNAME_RULES = `${USERNAME_MIN_LENGTH}–${USERNAME_MAX_LENGTH} characters: letters, digits, underscores and periods.`;
export const PASSWORD_RULES = `At least ${PASSWORD_MIN_LENGTH} characters. A passphrase of several words works well.`;

export function validateUsername(username: string): string | null {
	if (username.length === 0) return 'Enter a username.';
	if (!USERNAME_CHARACTERS.test(username)) {
		return 'Use only letters, digits, underscores and periods.';
	}
	if (username.length < USERNAME_MIN_LENGTH || username.length > USERNAME_MAX_LENGTH) {
		return `Use between ${USERNAME_MIN_LENGTH} and ${USERNAME_MAX_LENGTH} characters.`;
	}
	if (username.startsWith('.') || username.endsWith('.')) {
		return 'The username cannot start or end with a period.';
	}
	if (username.includes('..')) return 'The username cannot contain two periods in a row.';
	return null;
}

export function validateDisplayName(displayName: string): string | null {
	const graphemes = new Intl.Segmenter(undefined, { granularity: 'grapheme' }).segment(
		displayName.trim()
	);
	if ([...graphemes].length > DISPLAY_NAME_MAX_LENGTH) {
		return `Use at most ${DISPLAY_NAME_MAX_LENGTH} characters.`;
	}
	return null;
}

export function validateEmailAddress(email: string): string | null {
	const trimmed = email.trim();
	if (trimmed.length === 0) return 'Enter your email address.';
	if (!EMAIL_ADDRESS_SHAPE.test(trimmed)) {
		return 'Enter a valid email address, such as name@example.com.';
	}
	return null;
}

export function validateNewPassword(password: string): string | null {
	const length = [...password].length;
	if (length === 0) return 'Enter a password.';
	if (length < PASSWORD_MIN_LENGTH) {
		return `Use at least ${PASSWORD_MIN_LENGTH} characters. This password has ${length}.`;
	}
	if (length > PASSWORD_MAX_LENGTH) return `Use at most ${PASSWORD_MAX_LENGTH} characters.`;
	return null;
}

export function normalizeDisplayName(displayName: string): string | null {
	const trimmed = displayName.trim();
	return trimmed.length > 0 ? trimmed : null;
}
