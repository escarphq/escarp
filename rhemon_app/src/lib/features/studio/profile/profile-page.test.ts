// SPDX-License-Identifier: AGPL-3.0-only

import { beforeEach, describe, expect, it } from 'vitest';
import type { OwnProfileDocument } from '#lib/features/profiles/own-document.ts';
import { ADA, BEN, FakeDraftServer } from '../drafts/fake-services.ts';
import { ProfilePage } from './profile-page.svelte.ts';

const PUBLISHED: OwnProfileDocument = {
	revisionId: 'profile-1',
	publishedAt: '2026-12-18T09:00:00Z',
	language: 'en',
	visibility: 'public',
	redactionGeneration: 0,
	document: { schema: 1, root: 'root', nodes: {}, sources: {} }
};

let server: FakeDraftServer;
let page: ProfilePage;

beforeEach(() => {
	server = new FakeDraftServer();
	server.profile = PUBLISHED;
	page = new ProfilePage({
		account: ADA,
		published: PUBLISHED,
		api: server.profileDocuments,
		loadCredentials: server.loadCredentials
	});
});

describe('published profile page', () => {
	it('is made private and public again', async () => {
		expect(await page.setVisibility('private')).toEqual({ ok: true, value: undefined });
		expect(page.published?.visibility).toBe('private');
		await page.setVisibility('public');
		expect(server.profile?.visibility).toBe('public');
	});

	it('is deleted', async () => {
		await page.delete();
		expect(page.published).toBeNull();
		expect(server.profile).toBeNull();
	});

	it('is not deleted when a newer version was published elsewhere', async () => {
		server.profile = { ...PUBLISHED, revisionId: 'profile-2' };
		expect(await page.delete()).toMatchObject({ failure: { code: 'revision_conflict' } });
		expect(server.profile).not.toBeNull();
		expect(page.published?.revisionId).toBe('profile-2');
	});

	it('is never changed for another account', async () => {
		server.account = BEN;
		expect(await page.setVisibility('private')).toMatchObject({
			failure: { code: 'account_changed' }
		});
		expect(server.count('changeProfile')).toBe(0);
		expect(page.published?.visibility).toBe('public');
	});
});
