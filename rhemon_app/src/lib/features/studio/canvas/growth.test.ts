// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { applyTransaction } from '#lib/features/documents/operations.ts';
import type { ArticleDocument, Frame, Frames, NodeId } from '#lib/features/documents/types.ts';
import { findGrowth, makeRoomBelow } from './growth.ts';

const TABLE: Frame = { x: 100, y: 100, width: 400, height: 200, z: 1 };
const BELOW: Frame = { x: 100, y: 320, width: 400, height: 100, z: 2 };
const BESIDE: Frame = { x: 600, y: 100, width: 200, height: 200, z: 3 };
const BACKDROP: Frame = { x: 0, y: 0, width: 1000, height: 1000, z: 0 };
const FOOTER: Frame = { x: 700, y: 900, width: 100, height: 50, z: 4 };

function frames(entries: Record<NodeId, Frame>): Map<NodeId, Frame> {
	return new Map(Object.entries(entries));
}

describe('findGrowth', () => {
	it('reports an element that outgrew its frame over elements below it', () => {
		const placed = frames({ table: TABLE, below: BELOW, beside: BESIDE, backdrop: BACKDROP });

		expect(findGrowth(placed, new Map([['table', 260]]))).toEqual([
			{ id: 'table', height: 260, covered: ['below'] }
		]);
	});

	it('ignores growth that covers nothing and elements that fit', () => {
		const placed = frames({ table: TABLE, below: BELOW });

		expect(findGrowth(placed, new Map([['table', 210]]))).toEqual([]);
		expect(findGrowth(placed, new Map([['table', 200.5]]))).toEqual([]);
	});

	it('ignores rotated elements', () => {
		const placed = frames({ table: { ...TABLE, rotation: 10 }, below: BELOW });

		expect(findGrowth(placed, new Map([['table', 400]]))).toEqual([]);
	});
});

describe('makeRoomBelow', () => {
	function arrange(height: number, extra: Record<NodeId, Frame> = {}) {
		const placed = frames({
			table: TABLE,
			below: BELOW,
			beside: BESIDE,
			backdrop: BACKDROP,
			footer: FOOTER,
			...extra
		});
		const document: ArticleDocument = {
			schema: 1,
			root: 'article',
			nodes: {
				article: { type: 'article', children: [...placed.keys()] },
				...Object.fromEntries(
					[...placed].map(([id, frame]) => [
						id,
						{ type: 'shape', shape: 'rectangle', fill: '#000000', frames: { wide: frame } }
					])
				)
			},
			sources: {}
		};
		const [growth] = findGrowth(placed, new Map([['table', height]]));
		const operations = makeRoomBelow(placed, 'wide', growth);
		const { document: arranged } = applyTransaction(document, { label: 'Make room', operations });
		return (id: NodeId) => (arranged.nodes[id].frames as Frames).wide as Frame;
	}

	it('fits the frame to its content and moves everything below by the same distance', () => {
		const frameOf = arrange(300);

		expect(frameOf('table')).toEqual({ ...TABLE, height: 300 });
		expect(frameOf('below')).toEqual({ ...BELOW, y: 420 });
		expect(frameOf('footer')).toEqual({ ...FOOTER, y: 1000 });
		expect(frameOf('beside')).toEqual(BESIDE);
		expect(frameOf('backdrop')).toEqual(BACKDROP);
	});

	it('moves an element that started inside the old frame below the grown content', () => {
		const inside = { x: 100, y: 280, width: 400, height: 60, z: 5 };
		const frameOf = arrange(300, { inside });

		expect(frameOf('inside')).toEqual({ ...inside, y: 400 });
		expect(frameOf('below')).toEqual({ ...BELOW, y: 440 });
	});
});
