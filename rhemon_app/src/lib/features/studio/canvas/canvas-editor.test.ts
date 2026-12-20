// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { setFrame } from '#lib/features/documents/operations.ts';
import { CanvasEditor } from './canvas-editor.svelte.ts';

const FRAME = { x: 0, y: 100, width: 200, height: 100, z: 0 };

function createEditor(): CanvasEditor {
	return new CanvasEditor({
		schema: 1,
		root: 'article',
		nodes: {
			article: {
				type: 'article',
				children: ['shape'],
				layouts: { wide: { mode: 'free', width: 1000, height: 400, paddingBottom: 50 } }
			},
			shape: { type: 'shape', shape: 'rectangle', fill: '#112233', frames: { wide: FRAME } }
		},
		sources: {}
	});
}

describe('canvas area', () => {
	it('ends above the space kept below the elements', () => {
		const editor = createEditor();
		expect(editor.canvasArea).toEqual({ x: 0, y: 0, width: 1000, height: 350 });

		const moveToBottom = () => {
			const y = editor.canvasArea!.height - FRAME.height;
			editor.store.commit({
				label: 'Align bottom',
				operations: [setFrame('shape', 'wide', { ...FRAME, y })]
			});
			return editor.articleHeight;
		};

		expect(moveToBottom()).toBe(400);
		expect(moveToBottom()).toBe(400);
	});
});
