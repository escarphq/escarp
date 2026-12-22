// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { isRevocable, readInvitation, type Invitation } from './api.ts';

const invitation = {
	id: 'i1',
	kind: 'personal',
	status: 'active',
	email: 'grace@example.org',
	note: null,
	created_at: '2026-12-20T10:00:00Z',
	created_by: null,
	expires_at: null,
	redeemed_at: null,
	account: null,
	revoked_at: null,
	revoked_by: null,
	personal_data_erased_at: null
};

describe('readInvitation', () => {
	it('reads an invitation created on the command line', () => {
		expect(readInvitation(invitation)).toMatchObject({
			id: 'i1',
			kind: 'personal',
			status: 'active',
			email: 'grace@example.org',
			createdBy: null,
			account: null
		});
	});

	it('rejects unknown statuses and incomplete records', () => {
		expect(readInvitation({ ...invitation, status: 'used' })).toBeNull();
		expect(readInvitation({ ...invitation, kind: 'group' })).toBeNull();
		expect(readInvitation({ ...invitation, revoked_by: undefined })).toBeNull();
		expect(readInvitation({ ...invitation, account: { id: 'a1' } })).toBeNull();
	});
});

describe('isRevocable', () => {
	it('allows revoking until a confirmed account used the invitation', () => {
		const statuses = ['active', 'pending_verification', 'expired', 'redeemed', 'revoked'] as const;
		const revocable = statuses.filter((status) =>
			isRevocable({ ...(readInvitation(invitation) as Invitation), status })
		);
		expect(revocable).toEqual(['active', 'pending_verification', 'expired']);
	});
});
