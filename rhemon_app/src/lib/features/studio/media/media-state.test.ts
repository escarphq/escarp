// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import type { LibraryMedia, MediaAttribution } from '#lib/features/media/library-api.ts';
import { createMedia, mediaId } from './fake-media.ts';
import {
	createMediaEntry,
	describeCondition,
	describeMedia,
	findReleaseBlocker,
	formatByteSize,
	type MediaEntry
} from './media-state.ts';
import { listPublishBlockers } from './publish-blockers.ts';

function attribution(changes: Partial<MediaAttribution>): MediaAttribution {
	return { ...createMedia(1).attribution, ...changes };
}

describe('describeCondition', () => {
	it.each<[Partial<LibraryMedia>, string]>([
		[{ status: 'uploading' }, 'Uploading'],
		[{ status: 'pending' }, 'Processing'],
		[{ status: 'processing' }, 'Processing'],
		[{ status: 'failed', failure: 'invalid_image' }, 'Failed'],
		[{ status: 'removed' }, 'Removed'],
		[{}, 'Private'],
		[{ releasedAt: '2026-12-19T11:00:00Z' }, 'Released'],
		[{ visibility: 'public', publishedAt: '2026-12-19T11:00:00Z' }, 'Published']
	])('describes %j as %s', (changes, label) => {
		expect(describeCondition(createMedia(1, changes)).label).toBe(label);
	});
});

describe('findReleaseBlocker', () => {
	it('follows the requirements of every license', () => {
		const blocked = (changes: Partial<MediaAttribution>) =>
			findReleaseBlocker(attribution(changes))?.field;

		expect(blocked({})).toBe('license');
		expect(blocked({ license: 'CC-BY-4.0' })).toBe('creator');
		expect(blocked({ license: 'CC-BY-SA-4.0', creator: 'Ada' })).toBeUndefined();
		expect(blocked({ license: 'CC0-1.0' })).toBeUndefined();
		expect(blocked({ license: 'public-domain', creator: 'Ada' })).toBe('sourceUrl');
		expect(
			blocked({ license: 'public-domain', sourceUrl: 'https://example.org/' })
		).toBeUndefined();
	});
});

describe('media descriptions', () => {
	it('uses the first line of the description', () => {
		const media = createMedia(1, {
			attribution: attribution({ description: 'Granite\nin Saxony' })
		});
		expect(describeMedia(media)).toBe('Granite');
		expect(describeMedia(createMedia(1))).toMatch(/^Image from /);
	});

	it('formats byte sizes', () => {
		expect([10, 1536, 20_480, 5 * 1024 * 1024].map(formatByteSize)).toEqual([
			'0.1 KB',
			'1.5 KB',
			'20 KB',
			'5.0 MB'
		]);
	});
});

describe('listPublishBlockers', () => {
	const entries: Record<string, MediaEntry> = {
		[mediaId(1)]: createMediaEntry(createMedia(1)),
		[mediaId(2)]: createMediaEntry(createMedia(2, { releasedAt: '2026-12-19T11:00:00Z' })),
		[mediaId(3)]: createMediaEntry(createMedia(3, { visibility: 'public' })),
		[mediaId(4)]: createMediaEntry(createMedia(4, { status: 'processing' })),
		[mediaId(5)]: createMediaEntry(createMedia(5, { status: 'failed' })),
		[mediaId(6)]: { kind: 'removed', media: undefined },
		[mediaId(7)]: { kind: 'missing' },
		[mediaId(8)]: { kind: 'unavailable' }
	};

	it('names every image that the server would refuse once', () => {
		const numbers = [1, 1, 2, 3, 4, 5, 6, 7, 8];
		const ids = numbers.map((_, index) => `figure-${index}`);
		const document: ArticleDocument = {
			schema: 1,
			root: 'article',
			nodes: {
				article: { type: 'article', children: ids },
				...Object.fromEntries(
					numbers.map((number, index) => [
						ids[index],
						{ type: 'figure', media: mediaId(number), alt: '' }
					])
				)
			},
			sources: {}
		};
		const blockers = listPublishBlockers(document, ['article', ...ids], (id) => entries[id]);

		expect(blockers.map(({ nodeId, releasable }) => [nodeId, releasable])).toEqual([
			['figure-0', true],
			['figure-4', false],
			['figure-5', false],
			['figure-7', false]
		]);
	});

	it('treats background images like figures', () => {
		const document: ArticleDocument = {
			schema: 1,
			root: 'article',
			nodes: {
				article: {
					type: 'article',
					children: [],
					style: { background: { image: { media: mediaId(1), fit: 'cover' } } }
				}
			},
			sources: {}
		};
		const blockers = listPublishBlockers(document, ['article'], (id) => entries[id]);

		expect(blockers).toMatchObject([{ nodeId: 'article', mediaId: mediaId(1), releasable: true }]);
	});
});
