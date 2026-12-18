// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { buildDocumentTree } from '#lib/features/documents/tree.ts';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import { listNodeCitations, MISSING_SOURCE } from './citations.ts';
import { describeNodeStructure } from './structure.ts';

function text(value: string) {
	return [{ type: 'text', text: value }];
}

function cite(...sources: string[]) {
	return { type: 'citation', id: sources.join('-'), sources };
}

const DOCUMENT: ArticleDocument = {
	schema: 1,
	root: 'article',
	nodes: {
		article: { type: 'article', children: ['title', 'intro', 'ornament', 'origin'] },
		title: { type: 'heading', content: text('Granite') },
		intro: {
			type: 'text',
			blocks: [{ id: 'p1', type: 'paragraph', content: [...text('Rock'), cite('late')] }]
		},
		ornament: { type: 'shape', shape: 'ellipse', fill: '#000000' },
		origin: { type: 'section', children: ['origin-heading', 'origin-text'] },
		'origin-heading': { type: 'heading', content: text('Origin') },
		'origin-text': {
			type: 'text',
			blocks: [
				{
					id: 'p2',
					type: 'paragraph',
					content: [cite('early'), ...text('Magma'), cite('late', 'gone'), cite('late')]
				}
			]
		}
	},
	sources: {
		early: {
			csl: { title: 'Plutons', author: [{ family: 'Pitcher' }], issued: { 'date-parts': [[1997]] } }
		},
		late: { csl: { title: ' ' } }
	}
};

const TREE = buildDocumentTree(DOCUMENT);

describe('describeNodeStructure', () => {
	it('derives the section, depth, heading level and reading position', () => {
		expect(describeNodeStructure(DOCUMENT, TREE, 'origin-heading')).toEqual({
			readingPosition: 3,
			readingCount: 4,
			sectionDepth: 1,
			sectionTitle: 'Origin',
			headingLevel: 2
		});
		expect(describeNodeStructure(DOCUMENT, TREE, 'title')).toMatchObject({
			readingPosition: 1,
			sectionDepth: 0,
			sectionTitle: undefined,
			headingLevel: 1
		});
	});

	it('keeps decorative shapes outside the reading order', () => {
		expect(describeNodeStructure(DOCUMENT, TREE, 'ornament').readingPosition).toBeUndefined();
	});
});

describe('listNodeCitations', () => {
	it('lists each cited source once with its reading order number', () => {
		expect(listNodeCitations(DOCUMENT, TREE, DOCUMENT.nodes['origin-text'])).toEqual([
			{ sourceId: 'late', number: 1, title: 'Untitled source', byline: '', occurrences: 2 },
			{ sourceId: 'early', number: 2, title: 'Plutons', byline: 'Pitcher, 1997', occurrences: 1 },
			{ sourceId: 'gone', number: undefined, title: MISSING_SOURCE, byline: '', occurrences: 1 }
		]);
	});

	it('returns nothing for nodes without citations', () => {
		expect(listNodeCitations(DOCUMENT, TREE, DOCUMENT.nodes['origin-heading'])).toEqual([]);
	});
});
