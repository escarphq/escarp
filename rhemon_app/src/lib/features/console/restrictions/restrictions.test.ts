// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { ApiFailure } from '#lib/api/client.ts';
import { readRestriction } from './api.ts';
import { describeRestrictionFailure } from './failures.ts';

const wire = {
	id: '1',
	identity: { id: '2', username: 'mallory' },
	reason: 'Vandalism',
	internal_note: null,
	created_by: { id: '3', username: 'ada' },
	created_at: '2026-12-01T10:00:00Z',
	expires_at: '2026-12-08T10:00:00Z',
	ended_at: '2026-12-08T10:00:00Z',
	ended_by: null,
	end_note: null,
	state: 'expired'
};

describe('readRestriction', () => {
	it('reads every field', () => {
		expect(readRestriction(wire)).toEqual({
			id: '1',
			identity: { id: '2', username: 'mallory' },
			reason: 'Vandalism',
			internalNote: null,
			createdBy: { id: '3', username: 'ada' },
			createdAt: '2026-12-01T10:00:00Z',
			expiresAt: '2026-12-08T10:00:00Z',
			endedAt: '2026-12-08T10:00:00Z',
			endedBy: null,
			endNote: null,
			state: 'expired'
		});
		expect(readRestriction({ ...wire, state: 'paused' })?.state).toBe('paused');
	});

	it.each([
		['identity', null],
		['created_at', 'yesterday'],
		['expires_at', 7],
		['internal_note', 7]
	])('rejects an invalid %s', (field, value) => {
		expect(readRestriction({ ...wire, [field]: value })).toBeNull();
	});
});

describe('describeRestrictionFailure', () => {
	it.each([
		['permission_denied', 403, 'permissions that you do not have', false],
		['cannot_restrict_self', 409, 'your own account', false],
		['last_administrator', 409, 'last account with every permission', false],
		['already_restricted', 409, 'just restricted', true],
		['restriction_ended', 409, 'already ended', true],
		['not_found', 404, 'no longer exists', true]
	])('explains %s', (code, status, text, stale) => {
		const failure: ApiFailure = { kind: 'error', status, code, retryAfterSeconds: null };
		const described = describeRestrictionFailure(failure);

		expect(described.message).toContain(text);
		expect(described.stale).toBe(stale);
	});
});
