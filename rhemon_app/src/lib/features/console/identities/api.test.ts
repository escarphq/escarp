// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import {
	findIdentity,
	loadIdentity,
	loadIdentityPage,
	normalizeUsernameQuery,
	readActor,
	readIdentities,
	readListedIdentity
} from './api.ts';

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

describe('readListedIdentity', () => {
	it('requires the creation time', () => {
		expect(readListedIdentity({ ...identity, created_at: '2026-12-01T08:00:00Z' })).toMatchObject({
			username: 'grace',
			createdAt: '2026-12-01T08:00:00Z'
		});
		expect(readListedIdentity(identity)).toBeNull();
	});
});

describe('loadIdentityPage and loadIdentity', () => {
	it('lists newest first by cursor and loads one account by its encoded id', async () => {
		const requested: string[] = [];
		vi.stubGlobal('fetch', (path: string) => {
			requested.push(path);
			return Promise.resolve(
				path.startsWith('/api/v1/identities?')
					? Response.json({
							identities: [{ ...identity, created_at: '2026-12-01T08:00:00Z' }],
							next_cursor: 'c2'
						})
					: Response.json(identity)
			);
		});

		const page = await loadIdentityPage('c1');
		expect(page.ok && page.value.nextCursor).toBe('c2');
		expect(await loadIdentity('a/b')).toMatchObject({ ok: true, value: { username: 'grace' } });
		expect(requested).toEqual([
			'/api/v1/identities?limit=25&cursor=c1',
			'/api/v1/identities/a%2Fb'
		]);
	});
});
