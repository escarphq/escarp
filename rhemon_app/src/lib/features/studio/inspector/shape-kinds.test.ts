// SPDX-License-Identifier: AGPL-3.0-only

import { expect, it } from 'vitest';
import type { ShapeNode } from '#lib/features/documents/types.ts';
import { CanvasEditor } from '../canvas/canvas-editor.svelte.ts';
import { insertLine } from '../drawing/path-actions.ts';
import { changeShapeKinds } from './inspector-actions.ts';

function createEditor(shape?: ShapeNode): CanvasEditor {
	return new CanvasEditor({
		schema: 1,
		root: 'article',
		nodes: {
			article: {
				type: 'article',
				children: shape ? ['shape'] : [],
				layouts: { wide: { mode: 'free', width: 1200, height: 800 } }
			},
			...(shape ? { shape } : {})
		},
		sources: {}
	});
}

it('changes the kind of a shape in one step and drops a radius it cannot have', () => {
	const shape: ShapeNode = {
		type: 'shape',
		shape: 'rectangle',
		fill: '#123456',
		style: { radius: 12, border: { color: '#000000', width: 2 } },
		frames: { wide: { x: 0, y: 0, width: 100, height: 100, z: 0 } }
	};
	const editor = createEditor(shape);

	changeShapeKinds(editor, ['shape'], 'star');
	expect(editor.document.nodes.shape).toEqual({
		...shape,
		shape: 'star',
		style: { border: { color: '#000000', width: 2 } }
	});

	editor.store.undo();
	expect(editor.document.nodes.shape).toEqual(shape);
});

it('inserts a line as an open path with two points', () => {
	const editor = createEditor();

	insertLine(editor);
	const [id] = editor.selection.ids;
	expect(editor.document.nodes[id]).toMatchObject({ type: 'path', points: [{}, {}] });
	expect(editor.document.nodes[id]).not.toHaveProperty('closed');
});
