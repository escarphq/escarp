// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { ArticleListEntry } from '#lib/features/articles/api.ts';
import { arrangePreviews, groupFurtherArticles } from './arrangement.ts';
import type { ArticlePreview } from './previews.ts';

function entry(id: string, language = 'en'): ArticleListEntry {
	return {
		id,
		slug: id,
		language,
		title: id,
		createdAt: '2026-12-20T10:00:00Z',
		updatedAt: '2026-12-20T10:00:00Z',
		revision: { id: `${id}-r`, parentId: null, author: null, summary: '', createdAt: '' }
	};
}

function preview(id: string, illustrated = false): ArticlePreview {
	const image = {
		media: { src: `/${id}.webp`, width: 300, height: 200 },
		alt: '',
		fit: 'cover' as const
	};
	return illustrated
		? { article: entry(id), excerpt: '', image }
		: { article: entry(id), excerpt: '' };
}

function ids(previews: readonly ArticlePreview[]): string[] {
	return previews.map(({ article }) => article.id);
}

describe('arrangePreviews', () => {
	it('leads with the most recent illustrated article and keeps the order of the rest', () => {
		const { lead, illustrated, plain } = arrangePreviews([
			preview('a'),
			preview('b', true),
			preview('c', true),
			preview('d')
		]);

		expect(lead?.article.id).toBe('b');
		expect(ids(illustrated)).toEqual(['c']);
		expect(ids(plain)).toEqual(['a', 'd']);
	});

	it('fills the image grid only in complete rows once it holds a full row', () => {
		const previews = ['a', 'b', 'c', 'd', 'e', 'f'].map((id) => preview(id, true));

		const { lead, illustrated, plain } = arrangePreviews([...previews, preview('g')], 3);

		expect(lead?.article.id).toBe('a');
		expect(ids(illustrated)).toEqual(['b', 'c', 'd']);
		expect(ids(plain)).toEqual(['e', 'f', 'g']);
	});

	it('leads with the most recent article and lists the rest as text when none is illustrated', () => {
		const { lead, illustrated, plain } = arrangePreviews([preview('a'), preview('b')]);

		expect(lead?.article.id).toBe('a');
		expect(illustrated).toEqual([]);
		expect(ids(plain)).toEqual(['b']);
	});

	it('shows a single article only in the lead', () => {
		expect(arrangePreviews([preview('a')])).toEqual({
			lead: preview('a'),
			illustrated: [],
			plain: []
		});
	});

	it('has no lead without articles', () => {
		expect(arrangePreviews([])).toEqual({ lead: undefined, illustrated: [], plain: [] });
	});
});

describe('groupFurtherArticles', () => {
	it('groups articles not shown yet by language, the interface language first', () => {
		const articles = [
			entry('a', 'de'),
			entry('b', 'en'),
			entry('c', 'fr'),
			entry('d', 'en-GB'),
			entry('e', 'de')
		];

		const groups = groupFurtherArticles(articles, new Set(['b']), 'en');

		expect(
			groups.map(({ language, articles: entries }) => [language, entries.map(({ id }) => id)])
		).toEqual([
			['en-GB', ['d']],
			['de', ['a', 'e']],
			['fr', ['c']]
		]);
	});
});
