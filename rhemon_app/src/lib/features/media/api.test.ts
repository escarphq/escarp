// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it, vi } from 'vitest';
import type { ApiFetch } from '#lib/api/client.ts';
import { resolvePublicMedia } from './api.ts';

const MEDIA_ID = '0193f1a0-0000-7000-8000-000000000010';
const REMOVED_ID = '0193f1a0-0000-7000-8000-000000000011';
const MISSING_ID = '0193f1a0-0000-7000-8000-000000000012';

function variant(name: string, width: number, height: number) {
	return {
		name,
		content_type: 'image/webp',
		width,
		height,
		byte_size: 1000,
		url: `/api/v1/media/${MEDIA_ID}/variants/${name}`
	};
}

function libraryMedia(overrides: Record<string, unknown> = {}) {
	return {
		id: MEDIA_ID,
		status: 'ready',
		visibility: 'public',
		width: 4000,
		height: 3000,
		attribution: {
			description: 'A granite outcrop',
			creator: 'Ada Example',
			source_url: 'https://example.org/granite',
			license: 'CC-BY-SA-4.0',
			license_url: 'https://creativecommons.org/licenses/by-sa/4.0/'
		},
		variants: [
			variant('large', 2560, 1920),
			variant('small', 320, 240),
			variant('medium', 1280, 960)
		],
		...overrides
	};
}

function available(overrides: Record<string, unknown> = {}) {
	return { id: MEDIA_ID, status: 'available', media: libraryMedia(overrides) };
}

function respondWith(status: number, body: unknown) {
	return vi.fn<ApiFetch>(() =>
		Promise.resolve(
			new Response(JSON.stringify(body), {
				status,
				headers: { 'content-type': 'application/json' }
			})
		)
	);
}

describe('resolvePublicMedia', () => {
	it('resolves media in one request without credentials', async () => {
		const fetch = respondWith(200, { media: [available()] });

		const resolved = await resolvePublicMedia(fetch, [MEDIA_ID]);

		expect(fetch).toHaveBeenCalledTimes(1);
		expect(fetch).toHaveBeenCalledWith(
			`/api/v1/media/resolve?ids=${MEDIA_ID}`,
			expect.objectContaining({ method: 'GET', credentials: 'omit' })
		);
		expect(resolved).toEqual({
			[MEDIA_ID]: {
				status: 'available',
				media: {
					src: `/api/v1/media/${MEDIA_ID}/variants/medium`,
					width: 2560,
					height: 1920,
					sources: [
						{ url: `/api/v1/media/${MEDIA_ID}/variants/small`, width: 320 },
						{ url: `/api/v1/media/${MEDIA_ID}/variants/medium`, width: 1280 },
						{ url: `/api/v1/media/${MEDIA_ID}/variants/large`, width: 2560 }
					],
					credit: {
						author: 'Ada Example',
						license: 'CC BY-SA 4.0',
						licenseUrl: 'https://creativecommons.org/licenses/by-sa/4.0/',
						sourceUrl: 'https://example.org/granite'
					}
				}
			}
		});
	});

	it('maps mixed entries to their states', async () => {
		const fetch = respondWith(200, {
			media: [
				{ id: REMOVED_ID, status: 'removed' },
				available(),
				{ id: MISSING_ID, status: 'missing' }
			]
		});

		const resolved = await resolvePublicMedia(fetch, [MEDIA_ID, REMOVED_ID, MISSING_ID]);

		expect(fetch).toHaveBeenCalledWith(
			`/api/v1/media/resolve?ids=${MEDIA_ID},${REMOVED_ID},${MISSING_ID}`,
			expect.anything()
		);
		expect(resolved[MEDIA_ID]?.status).toBe('available');
		expect(resolved[REMOVED_ID]).toEqual({ status: 'removed' });
		expect(resolved[MISSING_ID]).toEqual({ status: 'missing' });
	});

	it('matches identifiers regardless of case', async () => {
		const fetch = respondWith(200, { media: [available()] });

		const resolved = await resolvePublicMedia(fetch, [MEDIA_ID.toUpperCase()]);

		expect(resolved[MEDIA_ID.toUpperCase()]?.status).toBe('available');
	});

	it('falls back to the largest variant when there is no medium variant', async () => {
		const small = { ...variant('small', 200, 300) };
		const fetch = respondWith(200, { media: [available({ variants: [small] })] });

		const resolved = await resolvePublicMedia(fetch, [MEDIA_ID]);

		expect(resolved[MEDIA_ID]).toMatchObject({
			status: 'available',
			media: { src: `/api/v1/media/${MEDIA_ID}/variants/small`, width: 200, height: 300 }
		});
	});

	it('ignores variants that do not follow the api contract', async () => {
		const fetch = respondWith(200, {
			media: [
				available({
					variants: [
						{ ...variant('small', 320, 240), url: 'https://tracker.example/pixel.webp' },
						{ ...variant('medium', 1280, 960), name: 'original' },
						{ ...variant('large', 2560, 1920), content_type: 'image/svg+xml' },
						{ ...variant('medium', 1280, 960), width: 0 },
						variant('medium', 1280, 960)
					]
				})
			]
		});

		const resolved = await resolvePublicMedia(fetch, [MEDIA_ID]);

		expect(resolved[MEDIA_ID]).toMatchObject({
			status: 'available',
			media: { sources: [{ url: `/api/v1/media/${MEDIA_ID}/variants/medium`, width: 1280 }] }
		});
	});

	it('drops attribution links without a web protocol', async () => {
		const fetch = respondWith(200, {
			media: [
				available({
					attribution: {
						description: '',
						creator: null,
						source_url: 'javascript:alert(1)',
						license: 'CC0-1.0',
						license_url: 'data:text/html,license'
					}
				})
			]
		});

		const resolved = (await resolvePublicMedia(fetch, [MEDIA_ID]))[MEDIA_ID];

		expect(resolved).toMatchObject({
			status: 'available',
			media: { credit: { author: '', license: 'CC0 1.0' } }
		});
		if (resolved?.status !== 'available') return;
		expect(resolved.media.credit?.sourceUrl).toBeUndefined();
		expect(resolved.media.credit?.licenseUrl).toBeUndefined();
	});

	it.each([
		['unpublished media', { visibility: 'unpublished' }, 'missing'],
		['media that is still processing', { status: 'processing', variants: [] }, 'missing'],
		['media without variants', { variants: [] }, 'missing'],
		['media without a license', { attribution: { license: null } }, 'unavailable'],
		['a different media id', { id: REMOVED_ID }, 'unavailable']
	])('does not display %s', async (_, overrides, expected) => {
		const resolved = await resolvePublicMedia(respondWith(200, { media: [available(overrides)] }), [
			MEDIA_ID
		]);

		expect(resolved[MEDIA_ID]).toEqual({ status: expected });
	});

	it('treats identifiers missing from the answer as unavailable', async () => {
		const resolved = await resolvePublicMedia(respondWith(200, { media: [available()] }), [
			MEDIA_ID,
			MISSING_ID
		]);

		expect(resolved[MISSING_ID]).toEqual({ status: 'unavailable' });
	});

	it.each([
		['a rejected request', respondWith(400, { error: { code: 'invalid_media_ids' } })],
		['a gateway timeout', respondWith(504, { error: { code: 'upstream_timeout' } })],
		['an unreachable api', vi.fn<ApiFetch>(() => Promise.reject(new TypeError('offline')))]
	])('reports every identifier as unavailable after %s', async (_, fetch) => {
		const resolved = await resolvePublicMedia(fetch, [MEDIA_ID, REMOVED_ID]);

		expect(resolved).toEqual({
			[MEDIA_ID]: { status: 'unavailable' },
			[REMOVED_ID]: { status: 'unavailable' }
		});
	});
});
