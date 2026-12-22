// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { setFrame, setNodeField } from '#lib/features/documents/operations.ts';
import { CommandRegistry } from '../core/commands.ts';
import {
	changeAutoLayout,
	changeGroupLayoutMode,
	describeGroupLayoutBlocker,
	updateFrame
} from './actions.ts';
import { CanvasEditor } from './canvas-editor.svelte.ts';
import { createCanvasCommands } from './commands.ts';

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

describe('layer locks', () => {
	function createLockedEditor(): CanvasEditor {
		return new CanvasEditor({
			schema: 1,
			root: 'article',
			nodes: {
				article: {
					type: 'article',
					children: ['title', 'card', 'free'],
					layouts: { wide: { mode: 'free', width: 1000, height: 400 } }
				},
				title: { type: 'heading', content: [], frames: { wide: { ...FRAME, y: 0 } } },
				card: {
					type: 'group',
					children: ['inner'],
					locked: true,
					layouts: { wide: { mode: 'free', width: 200, height: 100 } },
					frames: { wide: { ...FRAME, z: 1 } }
				},
				inner: { type: 'text', blocks: [], frames: { wide: FRAME } },
				free: {
					type: 'shape',
					shape: 'ellipse',
					fill: '#112233',
					frames: { wide: { ...FRAME, z: 2 } }
				}
			},
			sources: {}
		});
	}

	function measure(editor: CanvasEditor) {
		const rects = new Map(
			['title', 'card', 'free'].map((id) => [id, { x: 0, y: 0, width: 10, height: 10 }])
		);
		editor.measurement = { ...editor.measurement, rects };
	}

	it('locks descendants of locked containers', () => {
		const editor = createLockedEditor();

		expect([...editor.locks]).toEqual([
			['card', 'own'],
			['inner', 'inherited']
		]);
	});

	it('skips locked elements in hit testing and select all', () => {
		const editor = createLockedEditor();
		measure(editor);
		const commands = new CommandRegistry(createCanvasCommands(editor), false, () => false);

		expect(editor.hitOrder).toEqual(['free', 'title']);
		commands.run('select-all');
		expect(editor.selection.ids).toEqual(['free', 'title']);
	});

	it('keeps locked elements selectable but blocks moving and deleting them', () => {
		const editor = createLockedEditor();
		measure(editor);
		const commands = new CommandRegistry(createCanvasCommands(editor), false, () => false);
		editor.selection.replace(['card', 'free']);

		expect(editor.selectedIds).toEqual(['card', 'free']);
		expect(editor.can('card', 'select')).toBe(true);
		expect(editor.can('inner', 'editText')).toBe(true);
		expect(editor.can('inner', 'move')).toBe(false);
		for (const id of ['delete', 'nudge-left', 'layer-front', 'group']) {
			expect(commands.get(id)?.isAvailable()).toBe(false);
			expect(commands.get(id)?.unavailableReason?.()).toContain('Locked');
		}
		const before = editor.document;
		commands.run('nudge-left');
		commands.run('delete');
		expect(editor.document).toBe(before);
	});

	it('blocks layout and canvas size changes of locked groups', () => {
		const editor = createLockedEditor();
		const before = editor.document;

		expect(describeGroupLayoutBlocker(editor, 'card')).toContain('Locked');
		expect(describeGroupLayoutBlocker(editor, 'free')).toBeUndefined();
		changeGroupLayoutMode(editor, 'card', 'row');
		changeAutoLayout(editor, 'card', { gap: 12 });
		updateFrame(editor, 'card', { ...FRAME, width: 400, height: 200, z: 1 }, 'Resize');
		expect(editor.document).toBe(before);

		editor.store.commit({
			label: 'Unlock',
			operations: [setNodeField('card', 'locked', undefined)]
		});
		changeGroupLayoutMode(editor, 'card', 'row');
		expect(editor.document.nodes.card.layouts).toMatchObject({
			wide: { mode: 'auto', direction: 'row' }
		});
	});
});
