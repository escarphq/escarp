// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { buildDocumentTree } from '#lib/features/documents/tree.ts';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import { listBackgroundAssets, listFigureAssets, listSourceEntries } from './assets.ts';

const document: ArticleDocument = {
	schema: 1,
	root: 'article',
	nodes: {
		article: { type: 'article', children: ['title', 'photo', 'body', 'ornament'] },
		title: { type: 'heading', content: [{ type: 'text', text: 'Granite' }] },
		photo: {
			type: 'figure',
			media: 'asset',
			alt: 'A slab of red granite',
			caption: [{ type: 'text', text: 'Weathered granite' }]
		},
		body: {
			type: 'text',
			blocks: [
				{
					id: 'paragraph',
					type: 'paragraph',
					content: [
						{ type: 'text', text: 'Granite is common.' },
						{ type: 'citation', id: 'cite', sources: ['journal', 'book'] }
					]
				}
			]
		},
		ornament: { type: 'figure', media: 'asset', alt: '', decorative: true }
	},
	sources: {
		unused: { csl: { title: 'Rocks', publisher: 'Stone Press' } },
		book: {
			csl: {
				title: 'Igneous Rocks',
				editor: [{ family: 'Le Maitre', given: 'R. W.' }],
				issued: { 'date-parts': [[2002]] }
			}
		},
		journal: {
			csl: {
				title: 'Two contrasting granite types',
				author: [
					{ family: 'Chappell', given: 'B. W.' },
					{ family: 'White', given: 'A. J. R.' }
				],
				issued: { 'date-parts': [[2001]] }
			}
		}
	}
};

const tree = buildDocumentTree(document);

describe('listFigureAssets', () => {
	it('lists figures in reading order with their alternative text', () => {
		expect(listFigureAssets(document, tree)).toEqual([
			{
				id: 'photo',
				media: 'asset',
				label: 'A slab of red granite',
				caption: 'Weathered granite',
				decorative: false
			},
			{ id: 'ornament', media: 'asset', label: 'Decorative figure', caption: '', decorative: true }
		]);
	});
});

describe('listBackgroundAssets', () => {
	it('names the page and the elements that show a background image', () => {
		const style = { background: { image: { media: 'asset', fit: 'cover' as const } } };
		const styled: ArticleDocument = {
			...document,
			nodes: {
				...document.nodes,
				article: { ...document.nodes.article, style },
				title: { ...document.nodes.title, style }
			}
		};

		expect(listBackgroundAssets(styled, tree)).toEqual([
			{ id: 'article', media: 'asset', label: 'Background: Article' },
			{ id: 'title', media: 'asset', label: 'Background: Granite' }
		]);
	});
});

describe('listSourceEntries', () => {
	it('orders cited sources by citation number before uncited sources', () => {
		const entries = listSourceEntries(document, tree);

		expect(entries.map(({ id, number, title, byline }) => ({ id, number, title, byline }))).toEqual(
			[
				{
					id: 'journal',
					number: 1,
					title: 'Two contrasting granite types',
					byline: 'Chappell & White, 2001'
				},
				{ id: 'book', number: 2, title: 'Igneous Rocks', byline: 'Le Maitre, 2002' },
				{ id: 'unused', number: undefined, title: 'Rocks', byline: 'Stone Press' }
			]
		);
		expect(entries[0].citation).toContain('Two contrasting granite types');
	});

	it('lists removed sources under a neutral label', () => {
		const removed: ArticleDocument = {
			...document,
			sources: { ...document.sources, gone: { redacted: true } }
		};
		const entry = listSourceEntries(removed, tree).find(({ id }) => id === 'gone');

		expect(entry).toMatchObject({ number: undefined, title: 'Removed source', byline: '' });
		expect(entry?.citation).toBe('Removed source');
	});
});
