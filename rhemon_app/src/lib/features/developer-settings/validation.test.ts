// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import {
	normalizeBotUsername,
	normalizeSourceUrl,
	validateBotUsername,
	validateRequestReason,
	validateSourceUrl,
	validateTokenName
} from './validation.ts';

describe('bot usernames', () => {
	it('accepts names that end in bot, compared without regard to case', () => {
		expect(validateBotUsername(normalizeBotUsername(' Typo_FixBot '))).toBeNull();
	});

	it.each(['typo_fix', 'bot', 'typo..bot', 'typo fixbot'])('rejects %s', (username) => {
		expect(validateBotUsername(normalizeBotUsername(username))).not.toBeNull();
	});
});

describe('source addresses', () => {
	it('treats an empty address as none', () => {
		expect(normalizeSourceUrl('  ')).toBeNull();
		expect(validateSourceUrl(null)).toBeNull();
	});

	it.each([
		'http://example.org/bot',
		'https://user:secret@example.org',
		'javascript:alert(1)',
		'example.org',
		`https://example.org/${'a'.repeat(2000)}`
	])('rejects %s', (url) => {
		expect(validateSourceUrl(url)).not.toBeNull();
	});

	it('accepts an https address', () => {
		expect(validateSourceUrl('https://example.org/typo-fixbot')).toBeNull();
	});
});

describe('token names and reasons', () => {
	it('requires a single line for token names', () => {
		expect(validateTokenName('Nightly run')).toBeNull();
		expect(validateTokenName(' ')).not.toBeNull();
		expect(validateTokenName('a\nb')).not.toBeNull();
		expect(validateTokenName('a'.repeat(61))).not.toBeNull();
	});

	it('limits reasons to 1000 characters and 20 lines', () => {
		expect(validateRequestReason('Fixes typos in geology articles.')).toBeNull();
		expect(validateRequestReason('a'.repeat(1001))).not.toBeNull();
		expect(validateRequestReason(Array(21).fill('line').join('\n'))).not.toBeNull();
	});
});
