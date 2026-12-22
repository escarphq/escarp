// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import {
	listColorLocations,
	listDocumentColors,
	listPaletteLocations,
	replaceColor
} from './color-fields.ts';
import { resolveColor } from './colors.ts';
import { applyTransaction } from './operations.ts';
import type { ArticleDocument, DocumentNode } from './types.ts';

const fixtures = import.meta.glob<ArticleDocument>(
	['/src/lib/fixtures/documents/*.json', '!/src/lib/fixtures/documents/*.contract.json'],
	{ eager: true, import: 'default' }
);

function findColorStrings(value: unknown, trail: string, found: string[]) {
	if (typeof value === 'string') {
		if (resolveColor(value) !== undefined) found.push(trail);
		return;
	}
	if (Array.isArray(value)) {
		value.forEach((item, index) => findColorStrings(item, `${trail}.${index}`, found));
		return;
	}
	if (typeof value !== 'object' || value === null) return;
	for (const [key, item] of Object.entries(value)) findColorStrings(item, `${trail}.${key}`, found);
}

function createDocument(nodes: Record<string, DocumentNode>): ArticleDocument {
	return {
		schema: 1,
		root: 'article',
		nodes: {
			article: {
				type: 'article',
				children: Object.keys(nodes),
				style: { background: { color: '#FFEEDD' } }
			},
			...nodes
		},
		sources: {}
	};
}

const COLORED = createDocument({
	box: {
		type: 'shape',
		shape: 'rectangle',
		fill: '#ffeedd',
		style: {
			border: { color: '#112233', width: 2 },
			shadows: [{ x: 0, y: 4, blur: 8, color: '#ffeedd' }]
		}
	},
	line: {
		type: 'connector',
		from: { node: 'box' },
		to: { node: 'grid' },
		stroke: { color: '#112233', width: 2 }
	},
	grid: {
		type: 'table',
		columns: [{ id: 'c' }],
		rows: [{ cells: [{ id: 'x', content: [], fill: '#ffeedd' }] }],
		lines: { color: '#445566' }
	}
});

describe('color fields', () => {
	it('find every color in every fixture', () => {
		for (const [path, document] of Object.entries(fixtures)) {
			const found: string[] = [];
			for (const [id, node] of Object.entries(document.nodes)) findColorStrings(node, id, found);
			const located = [...listColorLocations(document), ...listPaletteLocations(document)].map(
				({ nodeId, path: steps }) => [nodeId, ...steps].join('.')
			);
			expect(located.toSorted(), path).toEqual(found.toSorted());
		}
	});

	it('lists the colors of a document by how often they are used', () => {
		expect(listDocumentColors(COLORED)).toEqual([
			{ color: '#ffeedd', uses: 4 },
			{ color: '#112233', uses: 2 },
			{ color: '#445566', uses: 1 }
		]);
	});

	it('replaces one color everywhere in one transaction that undo takes back', () => {
		const operations = replaceColor(COLORED, '#FFEEDD', '#0055aa');
		const { document, inverse } = applyTransaction(COLORED, { label: 'Replace', operations });

		expect(listDocumentColors(document)).toEqual([
			{ color: '#0055aa', uses: 4 },
			{ color: '#112233', uses: 2 },
			{ color: '#445566', uses: 1 }
		]);
		expect(document.nodes.box.style).toEqual({
			border: { color: '#112233', width: 2 },
			shadows: [{ x: 0, y: 4, blur: 8, color: '#0055aa' }]
		});
		expect(document.nodes.line).toBe(COLORED.nodes.line);
		expect(applyTransaction(document, inverse).document).toEqual(COLORED);
	});
});
