// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { buildDocumentTree } from '#lib/features/documents/tree.ts';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import { listOutlineEntries } from './entries.ts';

describe('listOutlineEntries', () => {
	it('lists the semantic tree in reading order without decorative shapes', () => {
		const document: ArticleDocument = {
			schema: 1,
			root: 'article',
			nodes: {
				article: { type: 'article', children: ['title', 'backdrop', 'history'] },
				title: { type: 'heading', content: [{ type: 'text', text: 'Granite' }] },
				backdrop: { type: 'shape', shape: 'ellipse', fill: '#000000' },
				history: { type: 'section', children: ['history-heading', 'timeline'] },
				'history-heading': { type: 'heading', content: [{ type: 'text', text: 'History' }] },
				timeline: { type: 'timeline' }
			},
			sources: {},
			layouts: {}
		};

		const entries = listOutlineEntries(document, buildDocumentTree(document), 'canvas');

		expect(
			entries.map(({ id, depth, label, locked, hasChildren }) => ({
				id,
				depth,
				label,
				locked,
				hasChildren
			}))
		).toEqual([
			{ id: 'article', depth: 0, label: 'Article', locked: true, hasChildren: true },
			{ id: 'title', depth: 1, label: 'Granite', locked: false, hasChildren: false },
			{ id: 'history', depth: 1, label: 'Section', locked: true, hasChildren: true },
			{ id: 'history-heading', depth: 2, label: 'History', locked: false, hasChildren: false },
			{ id: 'timeline', depth: 2, label: 'timeline', locked: true, hasChildren: false }
		]);
	});
});
