// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { containsVerificationToken, readVerificationToken } from './verification-token.ts';

const TOKEN = '0123456789abcdef'.repeat(4);

describe('readVerificationToken', () => {
	it('reads a complete token from the fragment', () => {
		expect(readVerificationToken(`#token=${TOKEN}`)).toEqual({ kind: 'found', token: TOKEN });
	});

	it('reports truncated or altered tokens as malformed', () => {
		expect(readVerificationToken(`#token=${TOKEN.slice(1)}`)).toEqual({ kind: 'malformed' });
		expect(readVerificationToken(`#token=${TOKEN.toUpperCase()}`)).toEqual({ kind: 'malformed' });
	});

	it('ignores fragments without a token', () => {
		expect(readVerificationToken('')).toEqual({ kind: 'missing' });
		expect(readVerificationToken('#main-content')).toEqual({ kind: 'missing' });
		expect(readVerificationToken('#token=')).toEqual({ kind: 'missing' });
	});
});

describe('containsVerificationToken', () => {
	it('does not mistake in-page links for a new verification link', () => {
		expect(containsVerificationToken('#main-content')).toBe(false);
		expect(containsVerificationToken('')).toBe(false);
	});

	it('recognizes complete and truncated verification links', () => {
		expect(containsVerificationToken(`#token=${TOKEN}`)).toBe(true);
		expect(containsVerificationToken(`#token=${TOKEN.slice(1)}`)).toBe(true);
	});
});
