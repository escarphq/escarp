// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { ArticleDocument, Inline, TableNode } from '#lib/features/documents/types.ts';
import { describeDuplicateBlocker, duplicateNodes } from './duplicate.ts';

const wide = { x: 0, y: 0, width: 100, height: 40, z: 0 };

const document: ArticleDocument = {
	schema: 1,
	root: 'article',
	nodes: {
		article: {
			type: 'article',
			children: ['removed', 'shape'],
			layouts: { wide: { mode: 'free', width: 1200, height: 800 } }
		},
		removed: { type: 'redacted', frames: { wide } },
		shape: { type: 'shape', shape: 'rectangle', fill: '#000000', frames: { wide } }
	},
	sources: {}
};

function createFormula(caption: Inline[]) {
	return { type: 'formula', tex: 'x^2', alt: 'x squared', caption, frames: { wide } };
}

describe('describeDuplicateBlocker', () => {
	it('refuses to duplicate removed content', () => {
		expect(describeDuplicateBlocker(document, ['removed'])).toBeDefined();
		expect(describeDuplicateBlocker(document, ['removed', 'shape'])).toBeDefined();
		expect(describeDuplicateBlocker(document, ['shape'])).toBeUndefined();
	});

	it('copies formulas with fresh citation ids', () => {
		const formula = createFormula([
			{ type: 'text', text: 'Proof ', marks: [{ type: 'strong' }] },
			{ type: 'math', tex: 'x' },
			{ type: 'citation', id: 'citation', sources: ['source'] }
		]);
		const nodes = { ...document.nodes, shape: formula };

		const [operation] = duplicateNodes({ ...document, nodes }, ['shape'], () => 'fresh');

		expect(describeDuplicateBlocker({ ...document, nodes }, ['shape'])).toBeUndefined();
		expect(operation.nodes.fresh).toMatchObject({
			tex: 'x^2',
			alt: 'x squared',
			caption: [{ type: 'text' }, { type: 'math', tex: 'x' }, { id: 'fresh' }]
		});
	});

	it.each<Inline>([
		{ type: 'widget' },
		{ type: 'redaction' },
		{ type: 'math', tex: 'x', origin: 'imported' },
		{ type: 'text', text: 'a', marks: [{ type: 'glow' }] }
	])('refuses to copy a formula whose caption contains %j', (inline) => {
		const nodes = { ...document.nodes, shape: createFormula([inline]) };

		expect(describeDuplicateBlocker({ ...document, nodes }, ['shape'])).toBeDefined();
	});
});

describe('duplicateNodes', () => {
	it('copies a figure with its image settings and a caption with new citation ids', () => {
		const crop = { x: 0.1, y: 0.2, width: 0.5, height: 0.4 };
		const figure = {
			type: 'figure',
			media: 'media-1',
			alt: 'A ridge',
			caption: [
				{ type: 'text', text: 'Ridge ' },
				{ type: 'citation', id: 'citation-1', sources: ['source-1'] }
			],
			crop,
			fit: 'contain',
			frames: { wide }
		};
		const source: ArticleDocument = {
			...document,
			nodes: {
				...document.nodes,
				article: { ...document.nodes.article, children: ['figure'] },
				figure
			}
		};
		let counter = 0;

		const [operation] = duplicateNodes(source, ['figure'], () => `new-${(counter += 1)}`);

		const copy = operation.nodes[operation.nodeId];
		expect(copy).toMatchObject({
			type: 'figure',
			media: 'media-1',
			alt: 'A ridge',
			crop,
			fit: 'contain'
		});
		expect(copy.caption).toEqual([
			{ type: 'text', text: 'Ridge ' },
			{ type: 'citation', id: 'new-2', sources: ['source-1'] }
		]);
		expect(describeDuplicateBlocker(source, ['figure'])).toBeUndefined();
	});
});

describe('duplicating named and locked nodes', () => {
	const grid = { count: 4, gutter: 8 };
	const named: ArticleDocument = {
		...document,
		nodes: {
			...document.nodes,
			article: { ...document.nodes.article, children: ['group'] },
			group: {
				type: 'group',
				children: ['shape'],
				layouts: { wide: { mode: 'free', width: 100, height: 40, columnGrid: grid } },
				name: 'Card',
				locked: true,
				frames: { wide }
			},
			shape: { ...document.nodes.shape, name: 'Backdrop', locked: true, stylePreset: 'card' }
		}
	};

	it('keeps names, style links and column grids and drops locks', () => {
		let counter = 0;

		const [operation] = duplicateNodes(named, ['group'], () => `copy-${(counter += 1)}`);

		expect(describeDuplicateBlocker(named, ['group'])).toBeUndefined();
		const group = operation.nodes[operation.nodeId];
		expect(group).toMatchObject({ name: 'Card', layouts: { wide: { columnGrid: grid } } });
		expect(group).not.toHaveProperty('locked');
		const [child] = group.children as string[];
		expect(operation.nodes[child]).toMatchObject({ name: 'Backdrop', stylePreset: 'card' });
		expect(operation.nodes[child]).not.toHaveProperty('locked');
	});

	it.each([
		['a blank name', { name: '  ' }],
		['a name of invisible characters', { name: '\u200b\u2060\u3164' }],
		['a name of a byte order mark', { name: '\ufeff' }],
		['a name with a control character', { name: 'a\u0007' }],
		['a name with a bidirectional override', { name: 'Jane\u202eeoD' }],
		['a name with a bidirectional isolate', { name: 'Jane\u2066Doe' }],
		['a name with a line separator', { name: 'Jane\u2028Doe' }],
		['a name that is too long', { name: 'n'.repeat(101) }],
		['a lock that is not a flag', { locked: 'yes' }]
	])('refuses %s', (_, fields) => {
		const nodes = { ...document.nodes, shape: { ...document.nodes.shape, ...fields } };

		expect(describeDuplicateBlocker({ ...document, nodes }, ['shape'])).toBeDefined();
	});

	it('refuses column grids outside the core limits', () => {
		const group = named.nodes.group;
		const nodes = {
			...named.nodes,
			group: {
				...group,
				layouts: { wide: { mode: 'free', width: 100, height: 40, columnGrid: { count: 25 } } }
			}
		};

		expect(describeDuplicateBlocker({ ...named, nodes }, ['group'])).toBeDefined();
	});
});

describe('duplicating charts', () => {
	const citation = { type: 'citation', id: 'citation', sources: ['source'] };

	function withChart(fields: Record<string, unknown>): ArticleDocument {
		const chart = {
			type: 'chart',
			chart: 'line',
			title: 'Rainfall',
			categories: ['2020'],
			series: [{ name: '', values: [1] }],
			yAxis: { title: 'mm', min: 0 },
			caption: [{ type: 'text', text: 'Source' }, citation],
			frames: { wide },
			...fields
		};
		return { ...document, nodes: { ...document.nodes, shape: chart } };
	}

	it('copies the data and gives citations new identifiers', () => {
		const source = withChart({});
		expect(describeDuplicateBlocker(source, ['shape'])).toBeUndefined();

		const [copy] = duplicateNodes(source, ['shape'], () => 'copy');
		const node = copy.nodes[copy.nodeId];
		expect(node.series).toEqual(source.nodes.shape.series);
		expect(node.caption).toEqual([
			{ type: 'text', text: 'Source' },
			{ ...citation, id: 'copy' }
		]);
	});

	it.each([
		{ caption: [{ type: 'redaction' }] },
		{ caption: [{ type: 'later' }] },
		{ series: [{ name: '', values: [1], later: true }] },
		{ yAxis: { later: true } },
		{ later: true }
	])('refuses content that must stay in place: %j', (fields) => {
		expect(describeDuplicateBlocker(withChart(fields), ['shape'])).toBeDefined();
	});
});

describe('duplicating tables', () => {
	function withTable(content: Inline[]): ArticleDocument {
		const table = {
			type: 'table',
			caption: [{ type: 'text', text: 'Rivers' }],
			columns: [{ width: 2 }, {}],
			rows: [{ cells: [{ id: 'cell', colspan: 2, fill: '#112233', content }] }],
			headerRows: 1,
			lines: { show: 'all' },
			frames: { wide }
		};
		const article = { ...document.nodes.article, children: ['table'] };
		return { ...document, nodes: { article, table } };
	}

	it('copies the whole table with fresh cell and citation ids', () => {
		let next = 0;
		const source = withTable([
			{ type: 'text', text: 'Nile', marks: [{ type: 'link', href: 'https://example.org' }] },
			{ type: 'citation', id: 'citation', sources: ['source'] }
		]);
		expect(describeDuplicateBlocker(source, ['table'])).toBeUndefined();
		const [{ nodeId, nodes }] = duplicateNodes(source, ['table'], () => `copy-${(next += 1)}`);
		const [cell] = (nodes[nodeId] as TableNode).rows[0].cells;
		expect(cell).toMatchObject({ colspan: 2, fill: '#112233' });
		expect(cell.id).toMatch(/^copy-/);
		expect(cell.content[1].id).toMatch(/^copy-/);
		expect(nodes[nodeId]).toMatchObject({ headerRows: 1, lines: { show: 'all' } });
	});

	it('refuses tables with removed or unknown content', () => {
		for (const inline of [
			{ type: 'redaction' },
			{ type: 'emoji' },
			{ type: 'text', text: 'a', marks: [{ type: 'highlight' }] },
			{ type: 'text', text: 'a', note: 'unknown' }
		]) {
			expect(describeDuplicateBlocker(withTable([inline]), ['table'])).toBeDefined();
		}
	});
});
