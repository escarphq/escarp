// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import {
	connectorCrossesArea,
	findAnchor,
	measureConnectorDistance,
	routeConnector,
	type ConnectorBox,
	type ConnectorLine,
	type ConnectorPoint
} from './connector-geometry.ts';
import { layoutConnectors, resolveConnector } from './connectors.ts';
import type { ArticleDocument, ConnectorNode, DocumentNode, Frame, GroupNode } from './types.ts';

const LINE: ConnectorLine = { route: 'straight', width: 2 };

function createBox(x: number, y: number, options: Partial<ConnectorBox> = {}): ConnectorBox {
	return { center: { x, y }, width: 100, height: 100, rotation: 0, ...options };
}

function expectPoint(actual: ConnectorPoint, x: number, y: number) {
	expect(actual.x).toBeCloseTo(x);
	expect(actual.y).toBeCloseTo(y);
}

function createConnector(change: Partial<ConnectorNode> = {}): ConnectorNode {
	return {
		type: 'connector',
		from: { node: 'a' },
		to: { node: 'b' },
		stroke: { color: '#112233', width: 2 },
		...change
	};
}

function createShape(frame: Frame): DocumentNode {
	return { type: 'shape', shape: 'rectangle', fill: '#336699', frames: { wide: frame } };
}

function createDocument(
	nodes: Record<string, DocumentNode>,
	children = Object.keys(nodes)
): ArticleDocument {
	return {
		schema: 1,
		root: 'article',
		nodes: {
			article: {
				type: 'article',
				children,
				layouts: { wide: { mode: 'free', width: 1200, height: 800 } }
			},
			...nodes
		},
		sources: {}
	};
}

function layoutWide(document: ArticleDocument, id = 'link') {
	return layoutConnectors(document).get(id)?.wide;
}

describe('findAnchor', () => {
	it('turns the sides with the element', () => {
		const box = createBox(0, 0, { width: 200, rotation: Math.PI / 2 });
		expectPoint(findAnchor(box, 'top'), 50, 0);
		expectPoint(findAnchor(box, 'right'), 0, 100);
	});

	it('lies on the outline of a triangle instead of its frame', () => {
		const box = createBox(0, 0, { shape: 'triangle' });
		expectPoint(findAnchor(box, 'top'), 0, -50);
		expectPoint(findAnchor(box, 'right'), 25, 0);
	});
});

describe('routeConnector', () => {
	it('ends straight lines on the outline of round shapes', () => {
		const geometry = routeConnector(
			{ box: createBox(0, 0, { shape: 'ellipse' }) },
			{ box: createBox(300, 300) },
			LINE
		)!;
		const reach = 50 * Math.SQRT1_2;
		expectPoint(geometry.points[0], reach, reach);
		expectPoint(geometry.points[1], 250, 250);
	});

	it('shortens the line below a filled marker and keeps the tip on the element', () => {
		const geometry = routeConnector(
			{ box: createBox(0, 0) },
			{ box: createBox(300, 0) },
			{ ...LINE, end: 'triangle' }
		)!;
		expect(geometry.line).toBe('M50 0L244 0');
		expect(geometry.markers).toHaveLength(1);
		expect(geometry.markers[0].data.startsWith('M250 0L')).toBe(true);
	});

	it('leaves and enters perpendicular to the sides', () => {
		const { points } = routeConnector(
			{ box: createBox(0, 0), side: 'right' },
			{ box: createBox(300, 300), side: 'top' },
			{ ...LINE, route: 'elbow' }
		)!;
		expect(points).toEqual([
			{ x: 50, y: 0 },
			{ x: 300, y: 0 },
			{ x: 300, y: 250 }
		]);
	});

	it('leads an elbow around elements when the sides face away from each other', () => {
		const from = createBox(0, 0);
		const to = createBox(300, 0);
		const geometry = routeConnector(
			{ box: from, side: 'left' },
			{ box: to, side: 'right' },
			{ ...LINE, route: 'elbow' }
		)!;
		const inside = (center: number) => ({
			left: center - 49,
			top: -49,
			right: center + 49,
			bottom: 49
		});
		expect(geometry.points.length).toBeGreaterThan(4);
		expect(connectorCrossesArea(geometry, inside(0))).toBe(false);
		expect(connectorCrossesArea(geometry, inside(300))).toBe(false);
	});

	it.each(['straight', 'elbow', 'curve'] as const)(
		'keeps a %s line within its bounds and close to its points',
		(route) => {
			const geometry = routeConnector(
				{ box: createBox(0, 0), side: 'bottom' },
				{ box: createBox(400, 260) },
				{ ...LINE, route, start: 'circle', end: 'arrow' }
			)!;
			const { x, y, width, height } = geometry.bounds;
			for (const point of geometry.points) {
				expect(point.x).toBeGreaterThan(x);
				expect(point.x).toBeLessThan(x + width);
				expect(point.y).toBeGreaterThan(y);
				expect(point.y).toBeLessThan(y + height);
				expect(measureConnectorDistance(geometry, point)).toBeCloseTo(0);
			}
			expect(measureConnectorDistance(geometry, { x: 400, y: -400 })).toBeGreaterThan(100);
		}
	);

	it('draws nothing between elements that share their centre and size', () => {
		const box = createBox(0, 0);
		expect(routeConnector({ box, side: 'top' }, { box, side: 'top' }, LINE)).toBeUndefined();
	});
});

describe('layoutConnectors', () => {
	const a = createShape({ x: 0, y: 0, width: 100, height: 100, z: 0 });
	const b = createShape({ x: 300, y: 0, width: 100, height: 100, z: 1 });

	it('follows the frames of each breakpoint', () => {
		const document = createDocument({ a, b, link: createConnector() });
		expect(layoutWide(document)?.points).toEqual([
			{ x: 100, y: 50 },
			{ x: 300, y: 50 }
		]);
		const moved = createDocument({
			a,
			b: createShape({ x: 500, y: 0, width: 100, height: 100, z: 1 }),
			link: createConnector()
		});
		expect(layoutWide(moved)?.points[1]).toEqual({ x: 500, y: 50 });
		expect(layoutConnectors(document).get('link')?.compact).toBeUndefined();
	});

	it('reaches into scaled and rotated groups', () => {
		const group: GroupNode = {
			type: 'group',
			children: ['b'],
			layouts: { wide: { mode: 'free', width: 100, height: 100 } },
			frames: { wide: { x: 400, y: 0, width: 200, height: 200, z: 1, rotation: 90 } }
		};
		const nested = createShape({ x: 0, y: 0, width: 50, height: 50, z: 0 });
		const document = createDocument({ a, group, b: nested, link: createConnector() }, [
			'a',
			'group',
			'link'
		]);
		const points = layoutWide(document)!.points;
		expectPoint(points[0], 100, 50);
		expectPoint(points[1], 500, 50);
	});

	it('has no geometry for elements in an automatic layout', () => {
		const group: GroupNode = {
			type: 'group',
			children: ['b'],
			layouts: { wide: { mode: 'auto', direction: 'row' } },
			frames: { wide: { x: 400, y: 0, width: 200, height: 200, z: 1 } }
		};
		const document = createDocument({ a, group, b, link: createConnector() }, [
			'a',
			'group',
			'link'
		]);
		expect(layoutWide(document)).toBeUndefined();
	});
});

describe('resolveConnector', () => {
	it('ignores unknown values and refuses connectors without a usable line', () => {
		const unknown = createConnector({ from: { node: 'a', side: 'middle' } } as never);
		expect(resolveConnector({ ...unknown, route: 'zigzag', end: 'star' })).toEqual({
			from: { node: 'a', side: undefined },
			to: { node: 'b', side: undefined },
			stroke: { color: '#112233', width: 2, line: undefined },
			route: 'straight',
			start: undefined,
			end: undefined
		});
		expect(resolveConnector({ ...createConnector(), stroke: { width: 2 } })).toBeUndefined();
		expect(resolveConnector({ ...createConnector(), to: { node: 'a' } })).toBeUndefined();
	});
});
