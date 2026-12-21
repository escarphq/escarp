// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { ApiFailure } from '#lib/api/client.ts';
import { describeSettingsFailure } from '#lib/features/account-settings/failures.ts';
import { readProtectionState } from './api.ts';
import { describeProtection } from './failures.ts';

const wire = { id: '1', reason: 'Edit war', created_at: '2026-12-01T10:00:00Z', expires_at: null };

function refuse(code: string, details?: Record<string, unknown>): ApiFailure {
	return { kind: 'error', status: 403, code, retryAfterSeconds: null, details };
}

describe('readProtectionState', () => {
	it('reads protected and unprotected articles', () => {
		expect(readProtectionState({ protection: null, can_edit: null })).toEqual({
			protection: null,
			canEdit: null
		});
		expect(readProtectionState({ protection: wire, can_edit: false })).toEqual({
			protection: { id: '1', reason: 'Edit war', createdAt: wire.created_at, expiresAt: null },
			canEdit: false
		});
	});

	it.each([null, {}, { protection: { ...wire, expires_at: 'soon' } }])('rejects %j', (body) => {
		expect(readProtectionState(body)).toBeNull();
	});
});

describe('describeProtection', () => {
	it('names the end when there is one', () => {
		expect(describeProtection(refuse('article_protected', { expires_at: null }))).toContain(
			'This article is protected.'
		);
		expect(
			describeProtection(refuse('article_protected', { expires_at: '2026-12-24T12:00:00Z' }))
		).toContain('until December 24, 2026');
	});

	it('leaves other failures alone', () => {
		expect(describeProtection(refuse('permission_denied'))).toBeNull();
		expect(describeProtection({ kind: 'unreachable' })).toBeNull();
	});

	it('is part of the general failure texts', () => {
		expect(describeSettingsFailure(refuse('article_protected'))).toContain('protected');
	});
});
