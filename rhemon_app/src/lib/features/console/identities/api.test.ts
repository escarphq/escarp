// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import { findIdentity, normalizeUsernameQuery, readActor, readIdentities } from './api.ts';

const identity = {
	id: '1',
	username: 'grace',
	display_name: 'Grace',
	kind: 'user',
	verified: true,
	restricted: false
};

afterEach(() => vi.unstubAllGlobals());

describe('readIdentities', () => {
	it('reads accounts and tolerates unknown kinds', () => {
		expect(readIdentities({ identities: [{ ...identity, kind: 'service' }] })).toEqual([
			{
				id: '1',
				username: 'grace',
				displayName: 'Grace',
				kind: 'service',
				verified: true,
				restricted: false
			}
		]);
	});

	it('reads a restriction that is hidden from the caller as null', () => {
		expect(readIdentities({ identities: [{ ...identity, restricted: null }] })).toMatchObject([
			{ username: 'grace', restricted: null }
		]);
	});

	it('rejects incomplete accounts', () => {
		expect(readIdentities({ identities: [{ ...identity, restricted: 'yes' }] })).toBeNull();
		expect(readIdentities({ identities: [{ ...identity, restricted: undefined }] })).toBeNull();
		expect(readIdentities({})).toBeNull();
	});
});

describe('readActor', () => {
	it('distinguishes the system from malformed actors', () => {
		expect(readActor(null)).toBeNull();
		expect(readActor({ id: '1', username: 'grace' })).toEqual({ id: '1', username: 'grace' });
		expect(readActor(undefined)).toBeUndefined();
		expect(readActor({ id: '1' })).toBeUndefined();
	});
});

describe('normalizeUsernameQuery', () => {
	it('accepts a leading at sign', () => {
		expect(normalizeUsernameQuery(' @grace ')).toBe('grace');
	});
});

describe('findIdentity', () => {
	it('only accepts the exact username among prefix matches', async () => {
		const requested: string[] = [];
		vi.stubGlobal('fetch', (path: string) => {
			requested.push(path);
			const identities = [identity, { ...identity, id: '2', username: 'grace.h' }];
			return Promise.resolve(Response.json({ identities }));
		});

		expect(await findIdentity('Grace.H')).toMatchObject({ ok: true, value: { id: '2' } });
		expect(await findIdentity('grac')).toEqual({ ok: true, value: null });
		expect(requested[0]).toBe('/api/v1/identities?query=Grace.H&limit=20');
	});
});
