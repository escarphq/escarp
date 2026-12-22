// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { isPrivate, readAdmitted, readInstanceSettings } from './instance.ts';
import { readInvitationFragment } from './invitation-link.ts';

describe('instance settings', () => {
	it('are read from the instance response', () => {
		expect(readInstanceSettings({ access: 'private', registration: 'invitation_only' })).toEqual({
			access: 'private',
			registration: 'invitation_only'
		});
	});

	it.each([
		null,
		{},
		{ access: 'hidden', registration: 'open' },
		{ access: 'public', registration: 'by_request' },
		{ access: 'public' }
	])('are unknown for %j', (body) => {
		expect(readInstanceSettings(body)).toBeNull();
	});

	it('count as private only when the instance says so', () => {
		expect(isPrivate({ access: 'private', registration: 'closed' })).toBe(true);
		expect(isPrivate({ access: 'public', registration: 'closed' })).toBe(false);
		expect(isPrivate(null)).toBe(false);
		expect(isPrivate(undefined)).toBe(false);
	});

	it('read the admission of a session', () => {
		expect(readAdmitted({ session: {}, admitted: true })).toBe(true);
		expect(readAdmitted({ session: {}, admitted: false })).toBe(false);
		expect(readAdmitted({ session: {} })).toBeNull();
	});
});

describe('invitation links', () => {
	it.each([
		['#code=RHMN-ABCDE-FGHJK-MNPQR-STVWX', 'RHMN-ABCDE-FGHJK-MNPQR-STVWX'],
		['code=rhmn-abcde', 'rhmn-abcde'],
		['#code=%20RHMN-ABCDE%20', 'RHMN-ABCDE'],
		['#other=1&code=RHMN-X', 'RHMN-X']
	])('read the code from %s', (hash, code) => {
		expect(readInvitationFragment(hash)).toBe(code);
	});

	it.each(['', '#', '#code=', '#code=%20', '#token=RHMN-X'])('have no code in %j', (hash) => {
		expect(readInvitationFragment(hash)).toBeUndefined();
	});
});
