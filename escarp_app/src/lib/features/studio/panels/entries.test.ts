// SPDX-License-Identifier: AGPL-3.0-only

import Circle from '@lucide/svelte/icons/circle';
import { describe, expect, it } from 'vitest';
import { buildDocumentTree } from '#lib/features/documents/tree.ts';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import { listAncestors, listLayerRows, listSelectionDescendants } from './entries.ts';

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
	sources: {}
};

const tree = buildDocumentTree(document);

function summarize(rows: ReturnType<typeof listLayerRows>) {
	return rows.map(({ id, depth, label, locked, expanded }) => ({
		id,
		depth,
		label,
		locked,
		expanded
	}));
}

describe('listLayerRows', () => {
	it('lists the whole tree in document order with readable labels', () => {
		const rows = listLayerRows(document, tree, 'canvas', { collapsed: new Set(), query: '' });

		expect(summarize(rows)).toEqual([
			{ id: 'article', depth: 0, label: 'Granite', locked: true, expanded: true },
			{ id: 'title', depth: 1, label: 'Title', locked: false, expanded: false },
			{ id: 'backdrop', depth: 1, label: 'Ellipse', locked: false, expanded: false },
			{ id: 'history', depth: 1, label: 'History', locked: true, expanded: true },
			{ id: 'history-heading', depth: 2, label: 'Heading', locked: false, expanded: false },
			{ id: 'timeline', depth: 2, label: 'timeline', locked: true, expanded: false }
		]);
		expect(rows.find((row) => row.id === 'history')).toMatchObject({
			parentId: 'article',
			position: 3,
			siblings: 3
		});
	});

	it('shows heading levels, decorative shapes and unknown elements', () => {
		const rows = listLayerRows(document, tree, 'canvas', { collapsed: new Set(), query: '' });
		const byId = new Map(rows.map((row) => [row.id, row]));

		expect(byId.get('title')?.typeLabel).toBe('Heading level 1');
		expect(byId.get('history-heading')?.typeLabel).toBe('Heading level 2');
		expect(byId.get('backdrop')?.icon).toBe(Circle);
		expect(byId.get('backdrop')?.note?.label).toBe('Decorative');
		expect(byId.get('timeline')?.note?.label).toBe('Unknown');
		expect(byId.get('history')?.note).toBeUndefined();
	});

	it('labels a profile root by its title', () => {
		const nodes = {
			...document.nodes,
			article: { type: 'profile', children: ['title', 'backdrop', 'history'] }
		};
		const profile = { ...document, nodes };
		const [root] = listLayerRows(profile, buildDocumentTree(profile), 'canvas', {
			collapsed: new Set(),
			query: ''
		});

		expect(root).toMatchObject({ label: 'Granite', typeLabel: 'Profile', locked: true });
	});

	it('hides the descendants of collapsed containers', () => {
		const rows = listLayerRows(document, tree, 'canvas', {
			collapsed: new Set(['history']),
			query: ''
		});

		expect(rows.map((row) => row.id)).toEqual(['article', 'title', 'backdrop', 'history']);
		expect(rows.at(-1)?.expanded).toBe(false);
	});

	it('keeps matches and their ancestors when filtering, even inside collapsed containers', () => {
		const rows = listLayerRows(document, tree, 'canvas', {
			collapsed: new Set(['history']),
			query: 'TIME'
		});

		expect(rows.map((row) => row.id)).toEqual(['article', 'history', 'timeline']);
	});

	it('finds headings by their text', () => {
		const rows = listLayerRows(document, tree, 'canvas', {
			collapsed: new Set(),
			query: 'history'
		});

		expect(rows.map((row) => row.id)).toEqual(['article', 'history', 'history-heading']);
	});

	it('matches element type labels', () => {
		const rows = listLayerRows(document, tree, 'canvas', { collapsed: new Set(), query: 'shape' });

		expect(rows.map((row) => row.id)).toEqual(['article', 'backdrop']);
	});
});

describe('listSelectionDescendants', () => {
	it('marks every row inside a selected container', () => {
		const rows = listLayerRows(document, tree, 'canvas', { collapsed: new Set(), query: '' });

		expect([...listSelectionDescendants(rows, new Set(['history']))]).toEqual([
			'history-heading',
			'timeline'
		]);
		expect(listSelectionDescendants(rows, new Set(['title'])).size).toBe(0);
	});
});

describe('listAncestors', () => {
	it('lists the ancestors from the nearest to the root', () => {
		expect(listAncestors(tree, 'timeline')).toEqual(['history', 'article']);
		expect(listAncestors(tree, 'article')).toEqual([]);
	});
});
