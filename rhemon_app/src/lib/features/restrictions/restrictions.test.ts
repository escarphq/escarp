// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { ApiFailure } from '#lib/api/client.ts';
import { describeSettingsFailure } from '#lib/features/account-settings/failures.ts';
import { readOwnRestrictionState } from './api.ts';
import { describeRestriction } from './failures.ts';

const wire = { id: '1', reason: 'Vandalism', created_at: '2026-12-01T10:00:00Z', expires_at: null };

function refuse(code: string, details?: Record<string, unknown>): ApiFailure {
	return { kind: 'error', status: 403, code, retryAfterSeconds: null, details };
}

describe('readOwnRestrictionState', () => {
	it('distinguishes no restriction from a malformed answer', () => {
		expect(readOwnRestrictionState({ restriction: null })).toEqual({ restriction: null });
		expect(readOwnRestrictionState({ restriction: wire })?.restriction?.reason).toBe('Vandalism');
		expect(readOwnRestrictionState({ account: {} })).toBeNull();
	});
});

describe('describeRestriction', () => {
	it('explains reason and end', () => {
		const text = describeRestriction(
			refuse('account_restricted', { reason: 'Vandalism', expires_at: '2026-12-24T12:00:00Z' })
		);

		expect(text).toContain('until December 24, 2026');
		expect(text).toContain('Reason: Vandalism');
	});

	it('works without details and leaves other failures alone', () => {
		expect(describeRestriction(refuse('account_restricted'))).toBe(
			'Your account is restricted and cannot make this change.'
		);
		expect(describeRestriction(refuse('permission_denied'))).toBeNull();
		expect(describeSettingsFailure(refuse('account_restricted'))).toContain('restricted');
	});
});
