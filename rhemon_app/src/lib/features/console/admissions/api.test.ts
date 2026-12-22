// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import {
	isUsernameFilter,
	loadPendingAccounts,
	readAdmission,
	readAdmissionSummary,
	readPendingAccount
} from './api.ts';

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

describe('readPendingAccount', () => {
	const pending = {
		id: 'a3',
		username: 'grace',
		display_name: 'Grace',
		registered_at: '2026-12-20T10:00:00Z',
		verified_at: null,
		restricted: null
	};

	it('reads a waiting account whose restriction is hidden', () => {
		expect(readPendingAccount(pending)).toEqual({
			id: 'a3',
			username: 'grace',
			displayName: 'Grace',
			registeredAt: '2026-12-20T10:00:00Z',
			verifiedAt: null,
			restricted: null
		});
	});

	it('rejects incomplete accounts', () => {
		expect(readPendingAccount({ ...pending, registered_at: 'soon' })).toBeNull();
		expect(readPendingAccount({ ...pending, restricted: 'no' })).toBeNull();
		expect(readPendingAccount({ ...pending, verified_at: undefined })).toBeNull();
	});
});

describe('readAdmissionSummary', () => {
	it('reads the counts and rejects negative ones', () => {
		expect(readAdmissionSummary({ admitted: 3, waiting: 0 })).toEqual({ admitted: 3, waiting: 0 });
		expect(readAdmissionSummary({ admitted: -1, waiting: 0 })).toBeNull();
		expect(readAdmissionSummary({ admitted: 1 })).toBeNull();
	});
});

describe('isUsernameFilter', () => {
	it('accepts empty and username-like filters only', () => {
		expect(isUsernameFilter('')).toBe(true);
		expect(isUsernameFilter('grace.h_1')).toBe(true);
		expect(isUsernameFilter('grace hopper')).toBe(false);
		expect(isUsernameFilter('g'.repeat(33))).toBe(false);
	});
});

describe('loadPendingAccounts', () => {
	afterEach(() => vi.unstubAllGlobals());

	it('asks for one page with the username filter and the cursor', async () => {
		const requested: string[] = [];
		vi.stubGlobal('fetch', (path: string) => {
			requested.push(path);
			return Promise.resolve(Response.json({ accounts: [], next_cursor: null }));
		});

		expect(await loadPendingAccounts('gr', 'next')).toEqual({
			ok: true,
			value: { items: [], nextCursor: null }
		});
		await loadPendingAccounts('', null);
		expect(requested).toEqual([
			'/api/v1/instance/admissions/pending?limit=25&username=gr&cursor=next',
			'/api/v1/instance/admissions/pending?limit=25'
		]);
	});
});
