// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import { findAttributionField, mediaApi, readLibraryMedia } from './library-api.ts';

const ID = '01900000-0000-7000-8000-000000000001';

const BODY = {
	id: ID,
	status: 'ready',
	visibility: 'unpublished',
	content_type: 'image/png',
	byte_size: 2048,
	width: 640,
	height: 480,
	attribution: {
		description: 'Granite',
		creator: 'Ada',
		source_url: 'https://example.org/granite',
		license: 'CC-BY-4.0',
		license_url: 'https://creativecommons.org/licenses/by/4.0/'
	},
	failure: null,
	created_at: '2026-12-19T10:00:00Z',
	released_at: null,
	published_at: null,
	variants: []
};

function stubFetch(body: unknown, status = 200) {
	const requests: { url: string; init: RequestInit | undefined }[] = [];
	vi.stubGlobal('fetch', (url: string, init?: RequestInit) => {
		requests.push({ url, init });
		return Promise.resolve(Response.json(body, { status }));
	});
	return requests;
}

const { signal } = new AbortController();

afterEach(() => vi.unstubAllGlobals());

describe('readLibraryMedia', () => {
	it('reads a complete medium', () => {
		expect(readLibraryMedia(BODY)).toMatchObject({
			id: ID,
			byteSize: 2048,
			attribution: { creator: 'Ada', sourceUrl: 'https://example.org/granite' },
			releasedAt: null
		});
	});

	it('drops links that are not web addresses', () => {
		const attribution = { ...BODY.attribution, source_url: 'javascript:alert(1)' };
		expect(readLibraryMedia({ ...BODY, attribution })?.attribution.sourceUrl).toBeNull();
	});

	it('rejects incomplete and unknown states', () => {
		expect(readLibraryMedia({ ...BODY, status: 'archived' })).toBeNull();
		expect(readLibraryMedia({ ...BODY, visibility: undefined })).toBeNull();
		expect(readLibraryMedia({ ...BODY, width: '640' })).toBeNull();
		expect(readLibraryMedia(null)).toBeNull();
	});
});

describe('mediaApi', () => {
	it('sends search, filters and cursor', async () => {
		const requests = stubFetch({ media: [BODY], next_cursor: 'next' });
		const outcome = await mediaApi.listOwn(
			{ search: ' red granite ', cursor: 'a b', status: 'failed', visibility: 'unpublished' },
			signal
		);

		expect(outcome).toMatchObject({ ok: true, value: { nextCursor: 'next' } });
		const url = new URL(requests[0].url, 'http://localhost');
		expect(url.pathname).toBe('/api/v1/account/media');
		expect(Object.fromEntries(url.searchParams)).toMatchObject({
			q: 'red granite',
			cursor: 'a b',
			status: 'failed',
			visibility: 'unpublished'
		});
	});

	it('changes only the given attribution fields', async () => {
		const requests = stubFetch({ media: BODY });
		await mediaApi.updateAttribution('token', ID, { sourceUrl: '' });
		expect(requests[0].init?.method).toBe('PATCH');
		expect(requests[0].init?.body).toBe('{"source_url":""}');
	});

	it('reads every lookup state', async () => {
		stubFetch({
			media: [
				{ id: ID, status: 'available', media: BODY },
				{ id: 'b', status: 'removed' },
				{ id: 'c', status: 'missing' }
			]
		});
		const outcome = await mediaApi.resolveOwn([ID, 'b', 'c']);
		expect(outcome.ok && outcome.value.map(({ status }) => status)).toEqual([
			'available',
			'removed',
			'missing'
		]);
	});
});

describe('findAttributionField', () => {
	it('maps the names of the API', () => {
		expect(findAttributionField('source_url')).toBe('sourceUrl');
		expect(findAttributionField('unknown')).toBeUndefined();
	});
});
