// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import { createShape, NEW_SHAPE_FILL, translateFrames } from './transforms.ts';

function createDocument(): ArticleDocument {
	return {
		schema: 1,
		root: 'article',
		nodes: {
			article: {
				type: 'article',
				children: ['title'],
				layouts: {
					wide: { mode: 'free', width: 1200, height: 1000 },
					compact: { mode: 'free', width: 360, height: 1400 }
				}
			},
			title: {
				type: 'heading',
				content: [],
				frames: {
					wide: { x: 0, y: 0, width: 600, height: 72, z: 4 },
					compact: { x: 0, y: 0, width: 300, height: 72, z: 1 }
				}
			}
		},
		sources: {}
	};
}

describe('translateFrames', () => {
	it('moves frames to whole design pixels and keeps their other fields', () => {
		const frames = new Map([['a', { x: 10, y: 20, width: 30, height: 40, z: 1, rotation: 5 }]]);

		expect(translateFrames(frames, 'wide', { x: 2.4, y: -0.6 })).toEqual([
			{
				type: 'setFrame',
				nodeId: 'a',
				breakpoint: 'wide',
				frame: { x: 12, y: 19, width: 30, height: 40, z: 1, rotation: 5 }
			}
		]);
	});
});

describe('createShape', () => {
	it('places a frame on top of every layout the document defines', () => {
		const shape = createShape(createDocument(), 'article', 'ellipse', 'wide', { x: 600, y: 300 });

		expect(shape).toEqual({
			type: 'shape',
			shape: 'ellipse',
			fill: NEW_SHAPE_FILL,
			frames: {
				compact: { x: 100, y: 10, width: 160, height: 160, z: 2 },
				wide: { x: 520, y: 220, width: 160, height: 160, z: 5 }
			}
		});
	});

	it('keeps the shape inside the canvas', () => {
		const shape = createShape(createDocument(), 'article', 'rectangle', 'wide', {
			x: 1190,
			y: -50
		});

		expect(shape.frames?.wide).toEqual({ x: 1040, y: 0, width: 160, height: 160, z: 5 });
	});
});
