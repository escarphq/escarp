// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';

export const USERNAME_MIN_LENGTH = 3;
export const USERNAME_MAX_LENGTH = 32;
export const DISPLAY_NAME_MAX_LENGTH = 64;
export const PASSWORD_MIN_LENGTH = 15;
export const PASSWORD_MAX_LENGTH = 128;

const USERNAME_CHARACTERS = /^[A-Za-z0-9_.]*$/;
const EMAIL_ADDRESS_SHAPE = /^[^\s@]+@[^\s@.]+(\.[^\s@.]+)+$/;

export function describePasswordRules(): string {
	return m.auth_password_rules({ min: PASSWORD_MIN_LENGTH });
}

export function describePasswordLengthLimits(): string {
	return m.auth_length_between({ min: PASSWORD_MIN_LENGTH, max: PASSWORD_MAX_LENGTH });
}

export function validateUsername(username: string): string | null {
	if (username.length === 0) return m.auth_username_missing();
	if (!USERNAME_CHARACTERS.test(username)) {
		return m.auth_username_characters();
	}
	if (username.length < USERNAME_MIN_LENGTH || username.length > USERNAME_MAX_LENGTH) {
		return m.auth_length_between({ min: USERNAME_MIN_LENGTH, max: USERNAME_MAX_LENGTH });
	}
	if (username.startsWith('.') || username.endsWith('.')) {
		return m.auth_username_period_edge();
	}
	if (username.includes('..')) return m.auth_username_period_row();
	return null;
}

export function validateDisplayName(displayName: string): string | null {
	const graphemes = new Intl.Segmenter(undefined, { granularity: 'grapheme' }).segment(
		displayName.trim()
	);
	if ([...graphemes].length > DISPLAY_NAME_MAX_LENGTH) {
		return m.auth_length_at_most({ max: DISPLAY_NAME_MAX_LENGTH });
	}
	return null;
}

export function validateEmailAddress(email: string): string | null {
	const trimmed = email.trim();
	if (trimmed.length === 0) return m.auth_email_missing();
	if (!EMAIL_ADDRESS_SHAPE.test(trimmed)) {
		return m.auth_email_invalid();
	}
	return null;
}

export function validateNewPassword(password: string): string | null {
	const length = [...password].length;
	if (length === 0) return m.auth_password_missing();
	if (length < PASSWORD_MIN_LENGTH) {
		return m.auth_password_too_short({ min: PASSWORD_MIN_LENGTH, length });
	}
	if (length > PASSWORD_MAX_LENGTH) return m.auth_length_at_most({ max: PASSWORD_MAX_LENGTH });
	return null;
}

export function normalizeDisplayName(displayName: string): string | null {
	const trimmed = displayName.trim();
	return trimmed.length > 0 ? trimmed : null;
}
