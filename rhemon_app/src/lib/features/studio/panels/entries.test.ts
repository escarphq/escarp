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

const READING = { breakpoint: 'wide', view: 'reading' } as const;

function summarize(rows: ReturnType<typeof listLayerRows>) {
	return rows.map(({ id, depth, label, uneditable, expanded }) => ({
		id,
		depth,
		label,
		uneditable,
		expanded
	}));
}

describe('listLayerRows', () => {
	it('lists the whole tree in document order with readable labels', () => {
		const rows = listLayerRows(document, tree, 'canvas', {
			...READING,
			collapsed: new Set(),
			query: ''
		});

		expect(summarize(rows)).toEqual([
			{ id: 'article', depth: 0, label: 'Granite', uneditable: true, expanded: true },
			{ id: 'title', depth: 1, label: 'Title', uneditable: false, expanded: false },
			{ id: 'backdrop', depth: 1, label: 'Ellipse', uneditable: false, expanded: false },
			{ id: 'history', depth: 1, label: 'History', uneditable: true, expanded: true },
			{ id: 'history-heading', depth: 2, label: 'Heading', uneditable: false, expanded: false },
			{ id: 'timeline', depth: 2, label: 'timeline', uneditable: true, expanded: false }
		]);
		expect(rows.find((row) => row.id === 'history')).toMatchObject({
			parentId: 'article',
			position: 3,
			siblings: 3
		});
	});

	it('shows heading levels, decorative shapes and unknown elements', () => {
		const rows = listLayerRows(document, tree, 'canvas', {
			...READING,
			collapsed: new Set(),
			query: ''
		});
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
			...READING,
			collapsed: new Set(),
			query: ''
		});

		expect(root).toMatchObject({ label: 'Granite', typeLabel: 'Profile', uneditable: true });
	});

	it('hides the descendants of collapsed containers', () => {
		const rows = listLayerRows(document, tree, 'canvas', {
			...READING,
			collapsed: new Set(['history']),
			query: ''
		});

		expect(rows.map((row) => row.id)).toEqual(['article', 'title', 'backdrop', 'history']);
		expect(rows.at(-1)?.expanded).toBe(false);
	});

	it('keeps matches and their ancestors when filtering, even inside collapsed containers', () => {
		const rows = listLayerRows(document, tree, 'canvas', {
			...READING,
			collapsed: new Set(['history']),
			query: 'TIME'
		});

		expect(rows.map((row) => row.id)).toEqual(['article', 'history', 'timeline']);
	});

	it('finds headings by their text', () => {
		const rows = listLayerRows(document, tree, 'canvas', {
			...READING,
			collapsed: new Set(),
			query: 'history'
		});

		expect(rows.map((row) => row.id)).toEqual(['article', 'history', 'history-heading']);
	});

	it('matches element type labels', () => {
		const rows = listLayerRows(document, tree, 'canvas', {
			...READING,
			collapsed: new Set(),
			query: 'shape'
		});

		expect(rows.map((row) => row.id)).toEqual(['article', 'backdrop']);
	});
});

describe('layer names, locks and stacking', () => {
	const designed: ArticleDocument = {
		schema: 1,
		root: 'article',
		nodes: {
			article: {
				type: 'article',
				children: ['title', 'card', 'history'],
				layouts: { wide: { mode: 'free', width: 1000, height: 800 } }
			},
			title: {
				type: 'heading',
				content: [{ type: 'text', text: 'Granite' }],
				frames: { wide: { x: 0, y: 0, width: 100, height: 40, z: 2 } }
			},
			card: {
				type: 'group',
				children: ['badge', 'link'],
				name: 'Hero card',
				locked: true,
				layouts: { wide: { mode: 'auto', direction: 'row', gap: 0, padding: 0, align: 'start' } },
				frames: { wide: { x: 0, y: 100, width: 300, height: 100, z: 0 } }
			},
			badge: { type: 'shape', shape: 'ellipse', fill: '#000000' },
			link: { type: 'shape', shape: 'rectangle', fill: '#000000' },
			history: { type: 'section', children: ['history-heading'] },
			'history-heading': {
				type: 'heading',
				content: [{ type: 'text', text: 'History' }],
				frames: { wide: { x: 0, y: 300, width: 100, height: 40, z: 1 } }
			}
		},
		sources: {}
	};
	const designedTree = buildDocumentTree(designed);

	it('prefers names, reports locks and ranks the stacking in reading order', () => {
		const rows = listLayerRows(designed, designedTree, 'canvas', {
			...READING,
			collapsed: new Set(),
			query: 'hero'
		});
		const all = listLayerRows(designed, designedTree, 'canvas', {
			...READING,
			collapsed: new Set(),
			query: ''
		});
		const byId = new Map(all.map((row) => [row.id, row]));

		expect(rows.map((row) => row.label)).toEqual(['Granite', 'Hero card']);
		expect(byId.get('card')).toMatchObject({ lock: 'own', lockable: true });
		expect(byId.get('badge')?.lock).toBe('inherited');
		expect(byId.get('article')).toMatchObject({ lock: undefined, lockable: false });
		expect(byId.get('title')?.stack).toEqual({ position: 1, count: 3 });
		expect(byId.get('card')?.stack).toEqual({ position: 3, count: 3 });
	});

	it('lists layout containers by stacking, front first, without sections', () => {
		const rows = listLayerRows(designed, designedTree, 'canvas', {
			breakpoint: 'wide',
			view: 'stacking',
			collapsed: new Set(),
			query: ''
		});

		expect(rows.map(({ id, depth, stack }) => [id, depth, stack?.position])).toEqual([
			['article', 0, undefined],
			['title', 1, 1],
			['history-heading', 1, 2],
			['card', 1, 3],
			['badge', 2, undefined],
			['link', 2, undefined]
		]);
		expect(rows.find((row) => row.id === 'title')?.stackEditable).toBe(true);
	});
});

describe('listSelectionDescendants', () => {
	it('marks every row inside a selected container', () => {
		const rows = listLayerRows(document, tree, 'canvas', {
			...READING,
			collapsed: new Set(),
			query: ''
		});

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
