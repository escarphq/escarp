// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { CanvasEditor } from './canvas-editor.svelte.ts';
import { renameLayer, toggleLayerLocks } from './layer-edits.ts';

function createEditor(): CanvasEditor {
	return new CanvasEditor({
		schema: 1,
		root: 'article',
		nodes: {
			article: { type: 'article', children: ['title', 'intro', 'outro'] },
			title: { type: 'heading', content: [] },
			intro: { type: 'text', blocks: [], locked: true },
			outro: { type: 'text', blocks: [] }
		},
		sources: {}
	});
}

describe('layer edits', () => {
	it('locks a mixed selection and unlocks a fully locked one, never the root', () => {
		const editor = createEditor();

		toggleLayerLocks(editor, ['article', 'intro', 'outro']);
		expect(editor.document.nodes.outro.locked).toBe(true);
		expect(editor.document.nodes.article.locked).toBeUndefined();

		toggleLayerLocks(editor, ['intro', 'outro']);
		expect(editor.document.nodes.intro).not.toHaveProperty('locked');
		expect(editor.document.nodes.outro).not.toHaveProperty('locked');
	});

	it('cleans names and removes empty ones', () => {
		const editor = createEditor();

		renameLayer(editor, 'intro', ' Lead\u202e ');
		expect(editor.document.nodes.intro.name).toBe('Lead');
		renameLayer(editor, 'intro', '   ');
		expect(editor.document.nodes.intro).not.toHaveProperty('name');
		expect(renameLayer(editor, 'article', 'Root')).toBe(false);
	});
});
