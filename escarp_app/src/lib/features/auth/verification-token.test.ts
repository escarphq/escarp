// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { readVerificationToken } from './verification-token.ts';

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
