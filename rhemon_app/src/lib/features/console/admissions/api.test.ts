// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { readAdmission } from './api.ts';

const admission = {
	account: { id: 'a1', username: 'grace' },
	source: 'administrator',
	invitation_id: null,
	granted_by: { id: 'a2', username: 'ada' },
	granted_at: '2026-12-20T10:00:00Z'
};

describe('readAdmission', () => {
	it('uses the account id as the list key', () => {
		expect(readAdmission(admission)).toEqual({
			id: 'a1',
			account: { id: 'a1', username: 'grace' },
			source: 'administrator',
			invitationId: null,
			grantedBy: { id: 'a2', username: 'ada' },
			grantedAt: '2026-12-20T10:00:00Z'
		});
	});

	it('rejects unknown sources', () => {
		expect(readAdmission({ ...admission, source: 'bulk' })).toBeNull();
		expect(readAdmission({ ...admission, granted_at: null })).toBeNull();
	});
});
