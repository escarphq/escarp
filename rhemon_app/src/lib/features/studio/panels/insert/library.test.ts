// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { applyTransaction } from '#lib/features/documents/operations.ts';
import { SHAPE_KINDS } from '#lib/features/documents/shapes.ts';
import { buildDocumentTree } from '#lib/features/documents/tree.ts';
import type { ArticleDocument, TableNode } from '#lib/features/documents/types.ts';
import { placeInsertion } from '../../canvas/placement.ts';
import { filterLibrary, isPlanned, LIBRARY } from './library.ts';
import { findBlockPreview } from './previews.ts';

function createIds() {
	let next = 0;
	return () => `00000000-0000-7000-8000-${String((next += 1)).padStart(12, '0')}`;
}

const document: ArticleDocument = {
	schema: 1,
	root: 'article',
	nodes: {
		article: {
			type: 'article',
			children: ['title'],
			layouts: { wide: { mode: 'free', width: 1200, height: 400 } }
		},
		title: {
			type: 'heading',
			content: [{ type: 'text', text: 'Granite' }],
			frames: { wide: { x: 64, y: 64, width: 600, height: 72, z: 0 } }
		}
	},
	sources: {}
};

describe('filterLibrary', () => {
	it('returns every group without a query', () => {
		expect(filterLibrary(LIBRARY, '  ')).toBe(LIBRARY);
	});

	it('matches labels, descriptions, keywords and group names case-insensitively', () => {
		const labels = (query: string) =>
			filterLibrary(LIBRARY, query).flatMap((group) => group.items.map((item) => item.label));

		expect(labels('ELLIPSE')).toEqual(['Ellipse']);
		expect(labels('infobox')).toEqual(['Key facts']);
		expect(labels('media')).toEqual(['Image', 'Video', 'Audio']);
		expect(labels('shape circle')).toEqual(['Ellipse']);
		expect(labels('nothing like this')).toEqual([]);
	});

	it('keeps every item identifier unique', () => {
		const ids = LIBRARY.flatMap((group) => group.items.map((item) => item.id));
		expect(new Set(ids).size).toBe(ids.length);
	});
});

describe('library presentation', () => {
	it('gives every item in a preview group its own schematic preview', () => {
		const previewItems = LIBRARY.filter((group) => group.display === 'preview').flatMap(
			(group) => group.items
		);

		expect(previewItems.length).toBeGreaterThan(0);
		for (const item of previewItems) expect(findBlockPreview(item.id)).toBeDefined();
	});

	it('marks only items without an implementation as planned', () => {
		const available = LIBRARY.flatMap((group) => group.items)
			.filter((item) => !isPlanned(item))
			.map((item) => item.id);

		expect(available).toEqual([
			'heading',
			'text',
			'list',
			...SHAPE_KINDS,
			'connector',
			'line',
			'image',
			'facts',
			'table',
			'chart',
			'formula'
		]);
	});
});

describe('content blueprints', () => {
	const contentItems = LIBRARY.flatMap((group) => group.items).filter(
		(item) => item.action.kind === 'content'
	);

	it.each(contentItems.map((item) => [item.id, item] as const))(
		'inserts %s as a framed, reachable node with unique ids',
		(_id, item) => {
			if (item.action.kind !== 'content') throw new Error('Expected a content item');
			const insertion = item.action.create(createIds());
			const { document: next } = applyTransaction(document, placeInsertion(document, insertion));
			const tree = buildDocumentTree(next);

			expect(tree.children.get('article')).toEqual(['title', insertion.nodeId]);
			for (const { id } of insertion.placed) {
				expect(tree.order).toContain(id);
				expect(next.nodes[id].frames).toHaveProperty('wide');
			}
		}
	);

	it('starts a table with a header row and empty cells', () => {
		const [table] = LIBRARY.flatMap(({ items }) => items).filter(({ id }) => id === 'table');
		if (table.action.kind !== 'content') throw new Error('Expected a content item');
		const { nodes, nodeId } = table.action.create(createIds());
		const node = nodes[nodeId] as TableNode;
		expect(node).toMatchObject({ type: 'table', columns: [{}, {}, {}], headerRows: 1 });
		expect(node.rows.map(({ cells }) => cells.length)).toEqual([3, 3, 3]);
		expect(node.rows.flatMap(({ cells }) => cells).every((cell) => cell.content.length === 0)).toBe(
			true
		);
	});

	it('starts a fact box with one empty entry', () => {
		const [facts] = LIBRARY.flatMap(({ items }) => items).filter(({ id }) => id === 'facts');
		if (facts.action.kind !== 'content') throw new Error('Expected a content item');
		const { nodes, nodeId } = facts.action.create(createIds());
		expect(nodes[nodeId]).toEqual({
			type: 'facts',
			entries: [{ id: '00000000-0000-7000-8000-000000000002', label: [], value: [] }]
		});
	});

	it('never inserts removal markers', () => {
		for (const item of contentItems) {
			if (item.action.kind !== 'content') throw new Error('Expected a content item');
			const { nodes } = item.action.create(createIds());
			expect(JSON.stringify(nodes)).not.toMatch(/"type":"redact(ed|ion)"/);
		}
	});

	it('starts a section with a heading that has visible text', () => {
		const heading = LIBRARY[0].items[0];
		if (heading.action.kind !== 'content') throw new Error('Expected a content item');
		const insertion = heading.action.create(createIds());
		const section = insertion.nodes[insertion.nodeId];
		const [headingId] = section.children as string[];

		expect(section.type).toBe('section');
		expect(insertion.nodes[headingId]).toEqual({
			type: 'heading',
			content: [{ type: 'text', text: 'New section' }]
		});
	});
});
