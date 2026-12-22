// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { resolveColumnGrid } from '#lib/features/documents/layout.ts';
import { applyTransaction } from '#lib/features/documents/operations.ts';
import type { ArticleDocument, Layouts } from '#lib/features/documents/types.ts';
import {
	changeColumnGrid,
	collectColumnLines,
	listColumns,
	suggestColumnGrid
} from './column-grid.ts';

function createDocument(layouts: Layouts): ArticleDocument {
	return {
		schema: 1,
		root: 'article',
		nodes: { article: { type: 'article', children: [], layouts } },
		sources: {}
	};
}

describe('column grid', () => {
	it('splits the width between margins and gutters', () => {
		expect(listColumns({ count: 3, gutter: 20, margin: 40 }, 360)).toEqual([
			{ start: 40, end: 120 },
			{ start: 140, end: 220 },
			{ start: 240, end: 320 }
		]);
		expect(listColumns({ count: 1, gutter: 0, margin: 0 }, 300)).toEqual([{ start: 0, end: 300 }]);
	});

	it('draws nothing when margins and gutters leave no room', () => {
		expect(listColumns({ count: 12, gutter: 24, margin: 48 }, 360)).toEqual([]);
		expect(listColumns({ count: 2, gutter: 0, margin: 50 }, 100)).toEqual([]);
	});

	it('suggests a grid that fits the width', () => {
		for (const width of [1200, 600, 200, 80]) {
			expect(listColumns(suggestColumnGrid(width), width).length).toBeGreaterThan(0);
		}
	});

	it('offers both edges of every column as snap lines', () => {
		const lines = collectColumnLines([{ start: 10, end: 30 }], {
			x: 0,
			y: 0,
			width: 50,
			height: 80
		});
		expect(lines).toEqual({
			x: [
				{ position: 10, start: 0, end: 80 },
				{ position: 30, start: 0, end: 80 }
			],
			y: []
		});
	});

	it('writes canonical values, keeps unknown fields and removes the grid again', () => {
		const document = createDocument({
			wide: {
				mode: 'free',
				width: 1200,
				height: 800,
				columnGrid: { count: 6, gutter: 10, extra: true }
			},
			compact: { mode: 'flow-later' }
		});
		const set = applyTransaction(document, {
			label: 'Grid',
			operations: changeColumnGrid(document, 'article', 'wide', { count: 8, gutter: 0, margin: 32 })
		}).document;
		const layouts = set.nodes.article.layouts as Layouts;
		expect(layouts.wide).toEqual({
			mode: 'free',
			width: 1200,
			height: 800,
			columnGrid: { count: 8, margin: 32, extra: true }
		});
		expect(layouts.compact).toEqual({ mode: 'flow-later' });
		expect(resolveColumnGrid(set.nodes.article, 'medium')).toEqual({
			count: 8,
			gutter: 0,
			margin: 32
		});

		const cleared = applyTransaction(set, {
			label: 'Grid',
			operations: changeColumnGrid(set, 'article', 'wide', undefined)
		}).document;
		expect((cleared.nodes.article.layouts as Layouts).wide).toEqual({
			mode: 'free',
			width: 1200,
			height: 800
		});
	});

	it('ignores grids outside free layouts and invalid grids', () => {
		const flow = createDocument({});
		expect(changeColumnGrid(flow, 'article', 'wide', { count: 4, gutter: 0, margin: 0 })).toEqual(
			[]
		);
		const invalid = createDocument({
			wide: { mode: 'free', width: 1200, height: 800, columnGrid: { count: 2.5 } }
		});
		expect(resolveColumnGrid(invalid.nodes.article, 'wide')).toBeUndefined();
	});
});
