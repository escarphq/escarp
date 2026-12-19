// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { applyTransaction } from '#lib/features/documents/operations.ts';
import type { ArticleDocument, PathNode, PathPoint } from '#lib/features/documents/types.ts';
import { describeDuplicateBlocker, duplicateNodes } from '../canvas/duplicate.ts';
import { groupNodesWithAutoLayout } from '../canvas/grouping.ts';
import {
	createPathNode,
	DEFAULT_STROKE,
	hitsPath,
	replacePathPoints,
	toDesignPath
} from './path-nodes.ts';

const CURVE: PathPoint[] = [
	{ x: 100.5, y: 200, out: { x: 40, y: -60 } },
	{ x: 260, y: 220, in: { x: -30, y: -20 } },
	{ x: 180, y: 320 }
];

function createDocument(nodes: ArticleDocument['nodes'] = {}): ArticleDocument {
	return {
		schema: 1,
		root: 'article',
		nodes: {
			article: {
				type: 'article',
				children: Object.keys(nodes),
				layouts: {
					wide: { mode: 'free', width: 1200, height: 800 },
					compact: { mode: 'free', width: 400, height: 900 }
				}
			},
			...nodes
		},
		sources: {}
	};
}

function createPath(closed = false): PathNode {
	const style = { stroke: DEFAULT_STROKE, fill: '#ffcc00' };
	return createPathNode(createDocument(), 'article', 'wide', CURVE, closed, style);
}

function designPoints(node: PathNode, breakpoint: 'wide' | 'compact' = 'wide') {
	const frame = node.frames![breakpoint]!;
	const box = { ...frame, rotation: frame.rotation ?? 0 };
	return toDesignPath({ box, width: node.width, height: node.height }, node.points);
}

function expectSamePoints(actual: readonly PathPoint[], expected: readonly PathPoint[]) {
	expect(actual).toHaveLength(expected.length);
	actual.forEach((point, index) => {
		expect(Math.hypot(point.x - expected[index].x, point.y - expected[index].y)).toBeLessThan(0.05);
	});
}

describe('path nodes', () => {
	it('places a drawing exactly where it was drawn and scales it for other layouts', () => {
		const node = createPath();

		expectSamePoints(designPoints(node), CURVE);
		expectSamePoints(
			designPoints(node, 'compact'),
			CURVE.map(({ x, y }) => ({ x: x / 3, y: y / 3 }))
		);
		expect(node.closed).toBeUndefined();
		expect(node.fill).toBeUndefined();
		expect(createPath(true)).toMatchObject({ closed: true, fill: '#ffcc00' });
	});

	it('keeps the other points in place when a resized, rotated path grows', () => {
		const node = createPath(true);
		node.frames!.wide = { x: 40, y: 60, width: 500, height: 90, rotation: 35, z: 2 };
		const document = createDocument({ path: node });
		const before = designPoints(node);
		const points = node.points.with(2, { x: 400, y: 500 });
		const { document: changed, inverse } = applyTransaction(document, {
			label: 'Move point',
			operations: replacePathPoints('path', node, points, true)
		});
		const moved = changed.nodes.path as PathNode;

		expectSamePoints(designPoints(moved).slice(0, 2), before.slice(0, 2));
		expect(moved.frames!.wide).toMatchObject({ rotation: 35, z: 2 });
		expect(applyTransaction(changed, inverse).document).toEqual(document);
	});

	it('removes the fill when a path is opened and preserves unknown fields', () => {
		const node = createPath(true);
		node.points[1].pressure = 0.5;
		const { document } = applyTransaction(createDocument({ path: node }), {
			label: 'Open path',
			operations: replacePathPoints('path', node, node.points, false)
		});

		expect(document.nodes.path).not.toHaveProperty('fill');
		expect(document.nodes.path).not.toHaveProperty('closed');
		expect((document.nodes.path as PathNode).points[1].pressure).toBe(0.5);
	});

	it('hits the stroke and the fill instead of the whole box', () => {
		const open = createPath();
		const closed = createPath(true);
		const box = { ...open.frames!.wide!, rotation: 0 };
		const closedBox = { ...closed.frames!.wide!, rotation: 0 };

		expect(hitsPath(open, box, { x: 260, y: 220 }, 4)).toBe(true);
		expect(hitsPath(open, box, { x: 170, y: 240 }, 4)).toBe(false);
		expect(hitsPath(closed, closedBox, { x: 170, y: 240 }, 4)).toBe(true);
	});

	it('keeps the visible size when an auto layout takes over', () => {
		const node = createPath();
		node.frames!.wide = { ...node.frames!.wide!, width: 400, height: 50 };
		const document = createDocument({ path: node });
		const grouped = applyTransaction(document, {
			label: 'Add auto layout',
			operations: groupNodesWithAutoLayout(document, ['path'], 'group', 'row')
		});
		const path = grouped.document.nodes.path as PathNode;

		expect(path.frames).toBeUndefined();
		expect(path).toMatchObject({ width: 400, height: 50 });
		expect(applyTransaction(grouped.document, grouped.inverse).document).toEqual(document);
	});

	it('duplicates drawings and groups with fresh identifiers', () => {
		const node = createPath();
		const group = { type: 'group', children: ['path'], frames: { ...node.frames } };
		const document = createDocument({ group, text: { type: 'text', blocks: [] } });
		document.nodes.path = { ...node, frames: undefined };
		delete document.nodes.path.frames;
		let next = 0;
		const operations = duplicateNodes(document, ['group'], () => `copy-${next++}`);
		const { document: copied } = applyTransaction(document, { label: 'Duplicate', operations });

		expect(copied.nodes.article.children).toEqual(['group', 'copy-0', 'text']);
		expect(copied.nodes['copy-0'].children).toEqual(['copy-1']);
		expect(copied.nodes['copy-1']).toEqual(document.nodes.path);
		expect(describeDuplicateBlocker(document, ['group'])).toBeUndefined();
		expect(describeDuplicateBlocker(document, ['text'])).toBeDefined();
	});
});
