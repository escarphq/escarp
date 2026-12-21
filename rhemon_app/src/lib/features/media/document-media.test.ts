// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it, vi } from 'vitest';
import type { ApiFetch } from '#lib/api/client.ts';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import {
	createMediaProblemResolver,
	createMediaResolver,
	listDocumentMedia,
	resolveDocumentMedia
} from './document-media.ts';

const REMOVED = '0193f1a0-0000-7000-8000-000000000021';
const UNKNOWN = '0193f1a0-0000-7000-8000-000000000022';

function figureDocument(...media: string[]): ArticleDocument {
	const figures = Object.fromEntries(
		media.map((id, index) => [`figure-${index}`, { type: 'figure', media: id, alt: '' }])
	);
	return {
		schema: 1,
		root: 'article',
		sources: {},
		nodes: {
			article: { type: 'article', children: ['title', ...Object.keys(figures)] },
			title: { type: 'heading', content: [{ type: 'text', text: 'Title' }] },
			...figures
		}
	};
}

function mediaId(index: number): string {
	return `0193f1a0-0000-7000-8000-${index.toString(16).padStart(12, '0')}`;
}

function requestedIds(input: RequestInfo | URL): string[] {
	const url = new URL(input instanceof Request ? input.url : input, 'http://app.test');
	return url.searchParams.get('ids')?.split(',') ?? [];
}

function answerResolve(statusFor: (id: string) => string) {
	return vi.fn<ApiFetch>((input) =>
		Promise.resolve(
			Response.json({
				media: requestedIds(input).map((id) => ({ id, status: statusFor(id) }))
			})
		)
	);
}

describe('listDocumentMedia', () => {
	it('lists every referenced medium once', () => {
		expect(listDocumentMedia(figureDocument(REMOVED, UNKNOWN, REMOVED))).toEqual([
			REMOVED,
			UNKNOWN
		]);
	});

	it('includes figures inside nested groups', () => {
		const document = figureDocument(REMOVED);
		document.nodes.article = { type: 'article', children: ['title', 'outer'] };
		document.nodes.outer = { type: 'group', children: ['inner'] };
		document.nodes.inner = { type: 'group', children: ['figure-0'] };

		expect(listDocumentMedia(document)).toEqual([REMOVED]);
	});

	it('includes background images of the page and its elements', () => {
		const document = figureDocument(REMOVED);
		const background = { image: { media: UNKNOWN, fit: 'cover' } };
		document.nodes.article = { ...document.nodes.article, style: { background } };
		document.nodes.title = { ...document.nodes.title, style: { background } };

		expect(listDocumentMedia(document)).toEqual([UNKNOWN, REMOVED]);
	});
});

describe('resolveDocumentMedia', () => {
	it('resolves all media of a document in one request', async () => {
		const fetch = answerResolve((id) => (id === REMOVED ? 'removed' : 'missing'));

		const media = await resolveDocumentMedia(fetch, figureDocument(REMOVED, UNKNOWN, REMOVED));

		expect(fetch).toHaveBeenCalledTimes(1);
		expect(requestedIds(fetch.mock.calls[0][0])).toEqual([REMOVED, UNKNOWN]);
		expect(media).toEqual({ [REMOVED]: { status: 'removed' }, [UNKNOWN]: { status: 'missing' } });
	});

	it('splits more than one hundred media into batches', async () => {
		const ids = Array.from({ length: 250 }, (_, index) => mediaId(index + 1));
		const fetch = answerResolve(() => 'missing');

		const media = await resolveDocumentMedia(fetch, figureDocument(...ids, ...ids.slice(0, 20)));

		const batches = fetch.mock.calls.map(([input]) => requestedIds(input));
		expect(batches.map((batch) => batch.length)).toEqual([100, 100, 50]);
		expect(batches.flat()).toEqual(ids);
		expect(Object.keys(media)).toHaveLength(250);
	});

	it('limits the number of parallel requests', async () => {
		let running = 0;
		let mostRunning = 0;
		const fetch = vi.fn<ApiFetch>(async (input) => {
			running += 1;
			mostRunning = Math.max(mostRunning, running);
			await new Promise((resolve) => setTimeout(resolve, 5));
			running -= 1;
			return Response.json({ media: requestedIds(input).map((id) => ({ id, status: 'missing' })) });
		});
		const ids = Array.from({ length: 900 }, (_, index) => mediaId(index + 1));

		await resolveDocumentMedia(fetch, figureDocument(...ids));

		expect(fetch).toHaveBeenCalledTimes(9);
		expect(mostRunning).toBe(4);
	});

	it('keeps other batches when one batch fails', async () => {
		const ids = Array.from({ length: 150 }, (_, index) => mediaId(index + 1));
		const fetch = vi.fn<ApiFetch>((input) => {
			const batch = requestedIds(input);
			if (batch.includes(ids[0])) return Promise.reject(new TypeError('offline'));
			return Promise.resolve(
				Response.json({ media: batch.map((id) => ({ id, status: 'missing' })) })
			);
		});

		const media = await resolveDocumentMedia(fetch, figureDocument(...ids));

		expect(media[ids[0]]).toEqual({ status: 'unavailable' });
		expect(media[ids[149]]).toEqual({ status: 'missing' });
	});

	it('never sends identifiers that are not uuids', async () => {
		const fetch = answerResolve(() => 'missing');

		const media = await resolveDocumentMedia(fetch, figureDocument('not-a-uuid', REMOVED));

		expect(requestedIds(fetch.mock.calls[0][0])).toEqual([REMOVED]);
		expect(media['not-a-uuid']).toEqual({ status: 'missing' });
	});

	it('skips the api for documents without figures', async () => {
		const fetch = vi.fn<ApiFetch>();

		expect(await resolveDocumentMedia(fetch, figureDocument())).toEqual({});
		expect(fetch).not.toHaveBeenCalled();
	});
});

describe('media resolvers', () => {
	const media = {
		[REMOVED]: { status: 'removed' as const },
		available: {
			status: 'available' as const,
			media: { src: '/image', width: 10, height: 10, credit: { author: '', license: 'CC0 1.0' } }
		}
	};

	it('resolve only available media', () => {
		const resolveMedia = createMediaResolver(media);

		expect(resolveMedia('available')?.src).toBe('/image');
		expect(resolveMedia(REMOVED)).toBeUndefined();
	});

	it('describe why media cannot be shown', () => {
		const describeProblem = createMediaProblemResolver(media);

		expect(describeProblem('available')).toBeUndefined();
		expect(describeProblem(REMOVED)).toBe('removed');
		expect(describeProblem(UNKNOWN)).toBe('missing');
	});
});
