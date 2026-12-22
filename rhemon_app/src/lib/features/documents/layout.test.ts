// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import {
	canonicalizeFrame,
	hasDesignedLayout,
	hasFreeLayout,
	mapLayoutContainers,
	readLayouts,
	resolveAutoLayout,
	resolveAutoLayouts,
	resolveFrame,
	resolveLayout,
	resolveLayouts
} from './layout.ts';
import { buildDocumentTree } from './tree.ts';
import type { ArticleDocument, DocumentNode, Frames, Layouts } from './types.ts';

const WIDE = { mode: 'free', width: 1200, height: 2400 } as const;
const MEDIUM = { mode: 'free', width: 800, height: 2000 } as const;
const COMPACT = { mode: 'free', width: 360, height: 1600 } as const;
const STACK = { mode: 'stack', direction: 'column' };
const AUTO = { mode: 'auto', direction: 'row', gap: 16, padding: 8, align: 'center' } as const;

function article(layouts?: Layouts): DocumentNode {
	return { type: 'article', children: [], layouts };
}

function group(layouts?: Layouts): DocumentNode {
	return { type: 'group', children: [], layouts };
}

function documentWith(nodes: ArticleDocument['nodes']): ArticleDocument {
	return { schema: 1, root: 'article', nodes, sources: {} };
}

describe('readLayouts', () => {
	it('reads layouts only from layout containers', () => {
		const layouts = { wide: WIDE };

		expect(readLayouts(article(layouts))).toBe(layouts);
		expect(readLayouts(group(layouts))).toBe(layouts);
		expect(readLayouts({ type: 'section', children: [], layouts })).toBeUndefined();
		expect(readLayouts({ type: 'cluster', children: [], layouts })).toBeUndefined();
		expect(readLayouts(undefined)).toBeUndefined();
	});
});

describe('resolveLayout', () => {
	it('ignores column grids and keeps them in the layouts', () => {
		const layouts = { wide: { ...WIDE, columnGrid: { count: 12, gutter: 24, margin: 64 } } };

		expect(resolveLayout(article(layouts), 'wide')).toEqual(
			resolveLayout(article({ wide: WIDE }), 'wide')
		);
		expect(readLayouts(article(layouts))?.wide).toHaveProperty('columnGrid.count', 12);
	});

	it('uses the own wide layout for wide containers', () => {
		expect(resolveLayout(article({ wide: WIDE, medium: MEDIUM }), 'wide')).toEqual({
			source: 'wide',
			width: 1200,
			height: 2400,
			paddingBottom: 0
		});
	});

	it('prefers the own medium layout and falls back to the wide layout', () => {
		expect(resolveLayout(article({ wide: WIDE, medium: MEDIUM }), 'medium')).toEqual({
			source: 'medium',
			width: 800,
			height: 2000,
			paddingBottom: 0
		});
		expect(resolveLayout(article({ wide: WIDE }), 'medium')).toEqual({
			source: 'wide',
			width: 1200,
			height: 2400,
			paddingBottom: 0
		});
	});

	it('never lets compact containers inherit another layout', () => {
		expect(resolveLayout(article({ wide: WIDE, medium: MEDIUM }), 'compact')).toBeUndefined();
		expect(resolveLayout(article({ compact: COMPACT }), 'compact')).toEqual({
			source: 'compact',
			width: 360,
			height: 1600,
			paddingBottom: 0
		});
	});

	it('renders unknown modes as flow without falling back', () => {
		expect(resolveLayout(article({ wide: STACK }), 'wide')).toBeUndefined();
		expect(resolveLayout(article({ wide: WIDE, medium: STACK }), 'medium')).toBeUndefined();
		expect(resolveLayout(article({ wide: STACK }), 'medium')).toBeUndefined();
	});

	it('treats invalid free canvases as flow', () => {
		expect(resolveLayout(article({ wide: { ...WIDE, width: 0 } }), 'wide')).toBeUndefined();
		expect(resolveLayout(article({ wide: { ...WIDE, height: Infinity } }), 'wide')).toBeUndefined();
		expect(
			resolveLayout(
				article({ wide: { width: 1200, height: 2400 } as unknown as typeof WIDE }),
				'wide'
			)
		).toBeUndefined();
		expect(resolveLayout(article(), 'wide')).toBeUndefined();
	});
});

describe('resolveLayouts', () => {
	it('resolves every breakpoint and reports whether any layout is free', () => {
		expect(resolveLayouts(article({ wide: WIDE }))).toEqual({
			medium: { source: 'wide', width: 1200, height: 2400, paddingBottom: 0 },
			wide: { source: 'wide', width: 1200, height: 2400, paddingBottom: 0 }
		});
		expect(hasFreeLayout(article({ wide: WIDE }))).toBe(true);
		expect(hasFreeLayout(article({ wide: STACK }))).toBe(false);
		expect(hasFreeLayout(article())).toBe(false);
	});
});

describe('resolveAutoLayout', () => {
	it('resolves auto layouts of groups along the breakpoint chain', () => {
		const expected = { source: 'wide', direction: 'row', gap: 16, padding: 8, align: 'center' };

		expect(resolveAutoLayout(group({ wide: AUTO }), 'wide')).toEqual(expected);
		expect(resolveAutoLayout(group({ wide: AUTO }), 'medium')).toEqual(expected);
		expect(resolveAutoLayout(group({ wide: AUTO }), 'compact')).toBeUndefined();
		expect(resolveLayout(group({ wide: AUTO }), 'wide')).toBeUndefined();
	});

	it('stops at the first own layout of another mode', () => {
		expect(resolveAutoLayout(group({ wide: AUTO, medium: WIDE }), 'medium')).toBeUndefined();
		expect(resolveLayout(group({ wide: AUTO, medium: WIDE }), 'medium')).toEqual({
			source: 'medium',
			width: 1200,
			height: 2400,
			paddingBottom: 0
		});
		expect(resolveAutoLayout(group({ wide: AUTO, medium: STACK }), 'medium')).toBeUndefined();
	});

	it('ignores auto layouts outside groups and invalid auto layouts', () => {
		expect(resolveAutoLayout(article({ wide: AUTO }), 'wide')).toBeUndefined();
		for (const invalid of [
			{ ...AUTO, direction: 'diagonal' },
			{ ...AUTO, align: 'baseline' },
			{ ...AUTO, gap: -1 },
			{ ...AUTO, padding: 1001 },
			{ ...AUTO, gap: '16px' }
		]) {
			expect(
				resolveAutoLayout(group({ wide: invalid as Layouts['wide'] }), 'wide')
			).toBeUndefined();
		}
	});

	it('resolves every breakpoint', () => {
		expect(Object.keys(resolveAutoLayouts(group({ wide: AUTO, compact: AUTO })))).toEqual([
			'compact',
			'medium',
			'wide'
		]);
	});
});

describe('layout containers', () => {
	const document = documentWith({
		article: { type: 'article', children: ['title', 'outer'] },
		title: { type: 'heading', content: [] },
		outer: { type: 'group', children: ['inner', 'text'] },
		inner: { type: 'group', children: ['shape'] },
		text: { type: 'text', blocks: [] },
		shape: { type: 'shape', shape: 'rectangle', fill: '#000000' }
	});
	const tree = buildDocumentTree(document);

	it('maps every node to its nearest layout container', () => {
		expect(Object.fromEntries(mapLayoutContainers(document, tree))).toEqual({
			title: 'article',
			outer: 'article',
			inner: 'outer',
			text: 'outer',
			shape: 'inner'
		});
	});

	it('reports designed layouts of the article and of groups', () => {
		expect(hasDesignedLayout(document, tree)).toBe(false);

		const withAutoGroup = documentWith({
			...document.nodes,
			inner: { type: 'group', children: ['shape'], layouts: { compact: AUTO } }
		});
		expect(hasDesignedLayout(withAutoGroup, buildDocumentTree(withAutoGroup))).toBe(true);

		const withFreeArticle = documentWith({
			...document.nodes,
			article: { type: 'article', children: ['title', 'outer'], layouts: { wide: WIDE } }
		});
		expect(hasDesignedLayout(withFreeArticle, buildDocumentTree(withFreeArticle))).toBe(true);
	});
});

describe('resolveFrame', () => {
	const frames: Frames = {
		wide: { x: 10, y: 20, width: 300, height: 100, z: 2 },
		compact: { x: 'left', y: 0, width: 100, height: 100, z: 1 } as unknown as Frames['compact']
	};

	it('returns the frame of the layout source', () => {
		const layout = resolveLayout(article({ wide: WIDE }), 'medium');

		expect(layout && resolveFrame(frames, layout)).toEqual(frames.wide);
	});

	it('rejects frames with invalid numbers', () => {
		expect(
			resolveFrame(frames, { source: 'compact', width: 360, height: 1600, paddingBottom: 0 })
		).toBeUndefined();
		expect(
			resolveFrame(undefined, { source: 'wide', width: 1200, height: 2400, paddingBottom: 0 })
		).toBeUndefined();
	});
});

describe('canonicalizeFrame', () => {
	it('rounds frame values to integers and keeps unknown fields', () => {
		expect(
			canonicalizeFrame({
				x: 10.4,
				y: -3.6,
				width: 99.5,
				height: 40,
				z: 2,
				rotation: 14.6,
				tint: 'x'
			})
		).toEqual({ x: 10, y: -4, width: 100, height: 40, z: 2, rotation: 15, tint: 'x' });
	});

	it('omits a zero rotation', () => {
		expect(canonicalizeFrame({ x: 0, y: 0, width: 1, height: 1, z: 0, rotation: 0.3 })).toEqual({
			x: 0,
			y: 0,
			width: 1,
			height: 1,
			z: 0
		});
	});
});
