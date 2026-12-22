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

const PRESET_STYLE = {
	typography: { color: '#112233' },
	background: {
		color: '#ffeedd',
		gradient: {
			type: 'linear',
			angle: 90,
			stops: [
				{ color: '#ffeedd', position: 0 },
				{ color: '#445566', position: 1 }
			]
		}
	},
	border: { color: '#112233', width: 2 },
	shadows: [{ x: 0, y: 4, blur: 8, color: '#ffeedd' }]
} as const;

const PRESETS = {
	...COLORED,
	nodes: {
		...COLORED.nodes,
		article: {
			...COLORED.nodes.article,
			stylePresets: [{ id: 'card', name: 'Card', style: PRESET_STYLE }]
		}
	}
} as ArticleDocument;

function expectEveryColorLocated(document: ArticleDocument, name: string) {
	const found: string[] = [];
	for (const [id, node] of Object.entries(document.nodes)) findColorStrings(node, id, found);
	const located = [...listColorLocations(document), ...listPaletteLocations(document)].map(
		({ nodeId, path: steps }) => [nodeId, ...steps].join('.')
	);
	expect(located.toSorted(), name).toEqual(found.toSorted());
}

describe('color fields', () => {
	it('find every color in every fixture', () => {
		for (const [path, document] of Object.entries(fixtures))
			expectEveryColorLocated(document, path);
	});

	it('find every color in style presets', () => {
		expectEveryColorLocated(PRESETS, 'style presets');
	});

	it('replace a color in style presets as well', () => {
		const { document } = applyTransaction(PRESETS, {
			label: 'Replace',
			operations: replaceColor(PRESETS, '#FFEEDD', '#0055aa')
		});
		const [preset] = document.nodes.article.stylePresets as { style: unknown }[];

		expect(JSON.stringify(preset.style)).not.toContain('#ffeedd');
		expect(JSON.stringify(preset.style).match(/#0055aa/g)).toHaveLength(3);
		expect(document.nodes.box.fill).toBe('#0055aa');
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
