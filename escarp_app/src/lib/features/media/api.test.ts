// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it, vi } from 'vitest';
import type { ApiFetch } from '#lib/api/client.ts';
import { loadPublicMedia } from './api.ts';

const MEDIA_ID = '0193f1a0-0000-7000-8000-000000000010';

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

function mediaBody(overrides: Record<string, unknown> = {}) {
	return {
		media: {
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
		}
	};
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

describe('loadPublicMedia', () => {
	it('resolves public media to its variants without credentials', async () => {
		const fetch = respondWith(200, mediaBody());

		const resolution = await loadPublicMedia(fetch, MEDIA_ID);

		expect(fetch).toHaveBeenCalledWith(
			`/api/v1/media/${MEDIA_ID}`,
			expect.objectContaining({ method: 'GET', credentials: 'omit' })
		);
		expect(resolution).toEqual({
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
		});
	});

	it('falls back to the largest variant when there is no medium variant', async () => {
		const fetch = respondWith(200, mediaBody({ variants: [variant('small', 200, 300)] }));

		const resolution = await loadPublicMedia(fetch, MEDIA_ID);

		expect(resolution).toMatchObject({
			status: 'available',
			media: { src: `/api/v1/media/${MEDIA_ID}/variants/small`, width: 200, height: 300 }
		});
	});

	it('ignores variants that do not follow the api contract', async () => {
		const fetch = respondWith(
			200,
			mediaBody({
				variants: [
					{ ...variant('small', 320, 240), url: 'https://tracker.example/pixel.webp' },
					{ ...variant('medium', 1280, 960), name: 'original' },
					{ ...variant('large', 2560, 1920), content_type: 'image/svg+xml' },
					{ ...variant('medium', 1280, 960), width: 0 },
					variant('medium', 1280, 960)
				]
			})
		);

		const resolution = await loadPublicMedia(fetch, MEDIA_ID);

		expect(resolution).toMatchObject({
			status: 'available',
			media: { sources: [{ url: `/api/v1/media/${MEDIA_ID}/variants/medium`, width: 1280 }] }
		});
	});

	it('drops attribution links without a web protocol', async () => {
		const fetch = respondWith(
			200,
			mediaBody({
				attribution: {
					description: '',
					creator: null,
					source_url: 'javascript:alert(1)',
					license: 'CC0-1.0',
					license_url: 'data:text/html,license'
				}
			})
		);

		const resolution = await loadPublicMedia(fetch, MEDIA_ID);

		expect(resolution).toMatchObject({
			status: 'available',
			media: { credit: { author: '', license: 'CC0 1.0' } }
		});
		if (resolution.status !== 'available') return;
		expect(resolution.media.credit.sourceUrl).toBeUndefined();
		expect(resolution.media.credit.licenseUrl).toBeUndefined();
	});

	it.each([
		['removed media', 410, { error: { code: 'media_removed' } }, 'removed'],
		['unknown media', 404, { error: { code: 'not_found' } }, 'missing'],
		['a server error', 500, { error: { code: 'internal_error' } }, 'unavailable']
	])('reports %s', async (_, status, body, expected) => {
		const resolution = await loadPublicMedia(respondWith(status, body), MEDIA_ID);

		expect(resolution).toEqual({ status: expected });
	});

	it.each([
		['media that is still processing', { status: 'processing', variants: [] }, 'missing'],
		['unpublished media', { visibility: 'unpublished' }, 'missing'],
		['media without variants', { variants: [] }, 'missing'],
		['a removed status', { status: 'removed' }, 'removed'],
		['media without a license', { attribution: { license: null } }, 'unavailable'],
		['a different media id', { id: '0193f1a0-0000-7000-8000-000000000011' }, 'unavailable']
	])('does not display %s', async (_, overrides, expected) => {
		const resolution = await loadPublicMedia(respondWith(200, mediaBody(overrides)), MEDIA_ID);

		expect(resolution).toEqual({ status: expected });
	});

	it('reports unreachable media as unavailable', async () => {
		const fetch = vi.fn<ApiFetch>(() => Promise.reject(new TypeError('offline')));

		expect(await loadPublicMedia(fetch, MEDIA_ID)).toEqual({ status: 'unavailable' });
	});
});
