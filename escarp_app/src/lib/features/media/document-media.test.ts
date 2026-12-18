// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it, vi } from 'vitest';
import type { ApiFetch } from '#lib/api/client.ts';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import {
	createMediaProblemResolver,
	createMediaResolver,
	listFigureMedia,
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

describe('listFigureMedia', () => {
	it('lists every referenced medium once', () => {
		expect(listFigureMedia(figureDocument(REMOVED, UNKNOWN, REMOVED))).toEqual([REMOVED, UNKNOWN]);
	});
});

describe('resolveDocumentMedia', () => {
	it('resolves each medium separately so one failure does not hide the others', async () => {
		const fetch = vi.fn<ApiFetch>((input) =>
			Promise.resolve(
				new Response(JSON.stringify({ error: { code: 'not_found' } }), {
					status: input === `/api/v1/media/${REMOVED}` ? 410 : 404,
					headers: { 'content-type': 'application/json' }
				})
			)
		);

		const media = await resolveDocumentMedia(fetch, figureDocument(REMOVED, UNKNOWN));

		expect(fetch).toHaveBeenCalledTimes(2);
		expect(media).toEqual({ [REMOVED]: { status: 'removed' }, [UNKNOWN]: { status: 'missing' } });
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
