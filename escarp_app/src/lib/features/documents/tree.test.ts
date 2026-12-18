// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { buildDocumentTree, isKnownNode, listReadingOrder } from './tree.ts';
import type { ArticleDocument, DocumentNode } from './types.ts';

function createDocument(nodes: Record<string, DocumentNode>): ArticleDocument {
	return { schema: 1, root: 'article', nodes, sources: {}, layouts: {} };
}

describe('listReadingOrder', () => {
	it('follows the tree depth first and leaves out shapes', () => {
		const document = createDocument({
			article: { type: 'article', children: ['title', 'backdrop', 'lead', 'history'] },
			title: { type: 'heading', content: [] },
			backdrop: { type: 'shape', shape: 'rectangle', fill: '#000000' },
			lead: { type: 'text', blocks: [] },
			history: { type: 'section', children: ['history-heading', 'history-text'] },
			'history-heading': { type: 'heading', content: [] },
			'history-text': { type: 'text', blocks: [] }
		});

		const tree = buildDocumentTree(document);

		expect(listReadingOrder(document, tree)).toEqual([
			'article',
			'title',
			'lead',
			'history',
			'history-heading',
			'history-text'
		]);
	});

	it('traverses the children of unknown nodes', () => {
		const document = createDocument({
			article: { type: 'article', children: ['title', 'timeline'] },
			title: { type: 'heading', content: [] },
			timeline: { type: 'timeline', children: ['event'], color: 'blue' },
			event: { type: 'text', blocks: [] }
		});

		const tree = buildDocumentTree(document);

		expect(listReadingOrder(document, tree)).toEqual(['article', 'title', 'timeline', 'event']);
		expect(isKnownNode(document.nodes.timeline)).toBe(false);
	});

	it('ignores missing, repeated and cyclic child references', () => {
		const document = createDocument({
			article: { type: 'article', children: ['title', 'missing', 'section', 'title'] },
			title: { type: 'heading', content: [] },
			section: { type: 'section', children: ['section-heading', 'article', 'title'] },
			'section-heading': { type: 'heading', content: [] }
		});

		const tree = buildDocumentTree(document);

		expect(tree.order).toEqual(['article', 'title', 'section', 'section-heading']);
		expect(tree.children.get('section')).toEqual(['section-heading']);
	});

	it('returns an empty tree when the root is missing', () => {
		const document = createDocument({});

		const tree = buildDocumentTree(document);

		expect(tree.root).toBeUndefined();
		expect(tree.order).toEqual([]);
	});
});
