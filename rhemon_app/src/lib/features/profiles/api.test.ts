// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it, vi } from 'vitest';
import type { ApiFetch } from '#lib/api/client.ts';
import {
	loadPublicProfile,
	loadPublicProfileDocument,
	readProfileAvatar,
	requireProfile
} from './api.ts';

const MEDIA_ID = '0193f1a0-0000-7000-8000-000000000001';

const avatar = {
	media_id: MEDIA_ID,
	attribution: {
		description: 'Portrait',
		creator: 'Ada',
		source_url: null,
		license: 'CC-BY-4.0',
		license_url: 'https://creativecommons.org/licenses/by/4.0/'
	},
	variants: [
		{
			name: 'small',
			url: `/api/v1/media/${MEDIA_ID}/variants/small`,
			content_type: 'image/webp',
			width: 320,
			height: 240,
			byte_size: 1000
		}
	]
};

const user = {
	username: 'ada',
	display_name: 'Ada Lovelace',
	biography: 'Mathematician',
	default_avatar_color: 6,
	avatar,
	registered_at: '2026-12-01T10:00:00Z',
	badges: [
		{
			id: 'summit',
			name: 'Summit',
			description: 'Reached the summit.',
			category: 'summit',
			shown_with_name: true
		},
		{ id: 'future', name: 'Future', description: '', category: 'unknown', shown_with_name: true }
	]
};

function respondWith(status: number, body: unknown) {
	return vi.fn<ApiFetch>(() => Promise.resolve(Response.json(body, { status })));
}

describe('loadPublicProfile', () => {
	it('reads a profile without credentials', async () => {
		const fetch = respondWith(200, { user });

		const outcome = await loadPublicProfile(fetch, 'ada');

		expect(fetch).toHaveBeenCalledWith(
			'/api/v1/users/ada',
			expect.objectContaining({ credentials: 'omit', cache: 'no-cache' })
		);
		const profile = requireProfile(outcome);
		expect(profile.displayName).toBe('Ada Lovelace');
		expect(profile.defaultAvatarColor).toBe(6);
		expect(profile.avatar?.variants).toHaveLength(1);
		expect(profile.avatar?.credit).toMatchObject({ author: 'Ada', license: 'CC BY 4.0' });
		expect(profile.badges.map(({ id }) => id)).toEqual(['summit']);
	});

	it('reads the public details of a bot', async () => {
		const bot = {
			description: 'Fixes broken links.',
			source_url: 'https://example.org/linkfixbot',
			owner: { username: 'ada' },
			state: 'paused',
			capabilities: ['articles.edit'],
			created_at: '2026-12-20T10:00:00Z'
		};

		const profile = requireProfile(
			await loadPublicProfile(respondWith(200, { user: { ...user, bot } }), 'linkfixbot')
		);

		expect(profile.bot).toEqual({
			description: 'Fixes broken links.',
			sourceUrl: 'https://example.org/linkfixbot',
			owner: 'ada',
			state: 'paused',
			capabilities: ['articles.edit'],
			createdAt: '2026-12-20T10:00:00Z'
		});
	});

	it('leaves out what it cannot read about a bot', async () => {
		const bot = {
			source_url: 'http://example.org',
			owner: null,
			state: 'sleeping',
			capabilities: ['articles.delete', 7, 'articles.edit'],
			created_at: 'yesterday'
		};

		const profile = requireProfile(
			await loadPublicProfile(respondWith(200, { user: { ...user, bot } }), 'linkfixbot')
		);

		expect(profile.bot).toEqual({
			description: '',
			sourceUrl: null,
			owner: null,
			state: null,
			capabilities: ['articles.edit'],
			createdAt: null
		});
	});

	it.each(['javascript:alert(1)', 'https://user:secret@example.org/', 'not a url'])(
		'drops the source %j of a bot',
		async (sourceUrl) => {
			const bot = { description: '', source_url: sourceUrl, owner: { username: 'ada' } };

			const profile = requireProfile(
				await loadPublicProfile(respondWith(200, { user: { ...user, bot } }), 'linkfixbot')
			);

			expect(profile.bot?.sourceUrl).toBeNull();
		}
	);

	it('reads a profile without bot details as a person', async () => {
		const profile = requireProfile(await loadPublicProfile(respondWith(200, { user }), 'ada'));

		expect(profile.bot).toBeUndefined();
	});

	it('encodes the requested name', async () => {
		const fetch = respondWith(404, { error: { code: 'not_found', message: '' } });
		await loadPublicProfile(fetch, '../account');
		expect(fetch).toHaveBeenCalledWith('/api/v1/users/..%2Faccount', expect.anything());
	});

	it('shows the profile without a picture when the avatar cannot be read', async () => {
		const outcome = await loadPublicProfile(
			respondWith(200, { user: { ...user, avatar: { media_id: MEDIA_ID } } }),
			'ada'
		);
		expect(requireProfile(outcome).avatar).toBeNull();
	});

	it.each([
		[404, 404],
		[500, 503],
		[429, 503]
	])('answers an API status %i with %i', async (apiStatus, pageStatus) => {
		const outcome = await loadPublicProfile(
			respondWith(apiStatus, { error: { code: 'any', message: '' } }),
			'ada'
		);
		expect(() => requireProfile(outcome)).toThrow(expect.objectContaining({ status: pageStatus }));
	});
});

describe('loadPublicProfileDocument', () => {
	const document = { schema: 1, root: 'root', nodes: { root: { type: 'profile' } }, sources: {} };

	it('reads the published document without credentials', async () => {
		const fetch = respondWith(200, {
			profile_document: {
				revision_id: MEDIA_ID,
				published_at: '2026-12-19T10:00:00Z',
				language: 'pt-BR',
				licence: { key: 'CC-BY-SA-4.0', terms_version: '1' },
				document
			}
		});

		expect(await loadPublicProfileDocument(fetch, 'ada')).toEqual({
			status: 'published',
			document,
			language: 'pt-BR',
			licence: { key: 'CC-BY-SA-4.0', termsVersion: '1' }
		});
		expect(fetch).toHaveBeenCalledWith(
			'/api/v1/users/ada/document',
			expect.objectContaining({ credentials: 'omit' })
		);
	});

	it.each([undefined, 'und', 'not a language'])(
		'shows the document without a known language for %s',
		async (language) => {
			const load = await loadPublicProfileDocument(
				respondWith(200, { profile_document: { language, document } }),
				'ada'
			);

			expect(load).toEqual({ status: 'published', document, language: '', licence: null });
		}
	);

	it.each([
		[404, 'none'],
		[500, 'unavailable'],
		[200, 'unavailable']
	])('answers status %i without a document as %s', async (status, expected) => {
		const load = await loadPublicProfileDocument(respondWith(status, {}), 'ada');
		expect(load).toEqual({ status: expected });
	});
});

describe('readProfileAvatar', () => {
	it('separates a missing picture from an unreadable one', () => {
		expect(readProfileAvatar(null)).toBeNull();
		expect(readProfileAvatar(undefined)).toBeUndefined();
		expect(readProfileAvatar({ ...avatar, attribution: null })).toBeUndefined();
	});

	it('rejects variant addresses outside the media API', () => {
		const variants = [{ ...avatar.variants[0], url: 'https://example.com/image.webp' }];
		expect(readProfileAvatar({ ...avatar, variants })).toBeUndefined();
	});
});
