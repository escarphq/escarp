// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { ArticleListEntry, ArticleListPreview } from '#lib/features/articles/api.ts';
import { omitPreview, PREVIEW_LIMIT, selectArticlePreviews } from './previews.ts';

const IMAGE: NonNullable<ArticleListPreview['image']> = {
	alt: 'A granite quarry',
	fit: 'cover',
	media: { src: '/api/v1/media/m/variants/medium', width: 1280, height: 640 }
};

function listEntry(index: number, preview?: ArticleListPreview | null): ArticleListEntry {
	const id = `01a28e00-0000-7000-8000-0000000001${String(index).padStart(2, '0')}`;
	return {
		id,
		slug: `a${index}`,
		language: 'en',
		title: `A${index}`,
		createdAt: '2026-12-20T10:00:00Z',
		updatedAt: '2026-12-20T10:00:00Z',
		revision: { id: `${id}-r`, parentId: null, author: null, summary: '', createdAt: '' },
		preview
	};
}

describe('selectArticlePreviews', () => {
	it('takes the excerpt and the image from the list entry', () => {
		const withImage = listEntry(1, { excerpt: 'Granite is a rock.', image: IMAGE });

		const [preview] = selectArticlePreviews([withImage]);

		expect(preview).toEqual({
			article: omitPreview(withImage),
			excerpt: 'Granite is a rock.',
			image: IMAGE
		});
		expect(preview.article).not.toHaveProperty('preview');
	});

	it('shows articles without a preview as plain entries', () => {
		const missing = listEntry(2, null);
		const absent = listEntry(3);
		const textOnly = listEntry(4, { excerpt: 'Basalt is fine.' });

		expect(selectArticlePreviews([missing, absent, textOnly])).toEqual([
			{ article: omitPreview(missing), excerpt: '' },
			{ article: absent, excerpt: '' },
			{ article: omitPreview(textOnly), excerpt: 'Basalt is fine.' }
		]);
	});

	it('keeps the order and at most the preview limit', () => {
		const entries = Array.from({ length: PREVIEW_LIMIT + 4 }, (_, index) => listEntry(index));

		const previews = selectArticlePreviews(entries);

		expect(previews.map(({ article }) => article)).toEqual(entries.slice(0, PREVIEW_LIMIT));
	});
});
