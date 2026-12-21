// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it, vi } from 'vitest';
import { deleteNode } from '#lib/features/documents/operations.ts';
import type { ArticleDocument, PathNode } from '#lib/features/documents/types.ts';
import { CanvasEditor } from '../canvas/canvas-editor.svelte.ts';
import { CanvasInteraction, type PointerTool } from '../canvas/interaction.svelte.ts';
import { Drawing, type DrawingToolId } from './drawing.svelte.ts';
import { DEFAULT_STROKE } from './path-nodes.ts';

const FULL_PATH: PathNode = {
	type: 'path',
	width: 10,
	height: 10,
	points: Array.from({ length: 2000 }, (_, index) => ({ x: index % 10, y: 0 })),
	frames: { wide: { x: 900, y: 700, width: 10, height: 10, z: 0 } }
};

function createDocument(nodes: ArticleDocument['nodes'] = {}): ArticleDocument {
	return {
		schema: 1,
		root: 'article',
		nodes: {
			article: {
				type: 'article',
				children: Object.keys(nodes),
				layouts: { wide: { mode: 'free', width: 1200, height: 800 } }
			},
			...nodes
		},
		sources: {}
	};
}

function createElement(): HTMLElement {
	return {
		getBoundingClientRect: () => ({ left: 0, top: 0 }),
		setPointerCapture: () => {}
	} as unknown as HTMLElement;
}

function createPointerEvent(x: number, y: number): PointerEvent {
	return {
		clientX: x,
		clientY: y,
		pointerId: 1,
		pointerType: 'mouse',
		button: 0,
		target: null,
		preventDefault: () => {}
	} as unknown as PointerEvent;
}

function createKey(key: string, modifiers: Partial<KeyboardEvent> = {}): KeyboardEvent {
	return { key, ctrlKey: false, ...modifiers } as KeyboardEvent;
}

function createStage(tool: DrawingToolId, document = createDocument()) {
	const editor = new CanvasEditor(document);
	const drawing: Drawing = new Drawing(editor, () => drawing.setTool(undefined));
	const interaction = new CanvasInteraction(editor, () => []);
	const element = createElement();
	interaction.pointerTools = [drawing];
	drawing.setTool(tool);

	const press = (x: number, y: number) =>
		interaction.pointerDown(createPointerEvent(x, y), element);
	const move = (x: number, y: number) => interaction.pointerMove(createPointerEvent(x, y), element);
	const lift = (x: number, y: number) => interaction.pointerUp(createPointerEvent(x, y), element);
	const click = (x: number, y: number) => {
		press(x, y);
		lift(x, y);
	};
	const listPaths = () =>
		Object.entries(editor.store.committedDocument.nodes).filter(
			(entry): entry is [string, PathNode] => entry[1].type === 'path'
		);
	return { editor, drawing, interaction, press, move, lift, click, listPaths };
}

describe('pen', () => {
	it('keeps the segment and the canvas usable when Enter is pressed before the pointer is released', () => {
		const { editor, drawing, interaction, press, lift, click, listPaths } = createStage('pen');
		click(100, 100);
		press(200, 100);

		expect(drawing.handleKey(createKey('Enter'))).toBe(true);
		expect(() => lift(200, 100)).not.toThrow();

		expect(interaction.gesturing).toBe(false);
		expect(listPaths()).toHaveLength(1);
		expect(editor.selection.ids).toEqual([listPaths()[0][0]]);
		drawing.setTool('pen');
		click(400, 400);
		click(500, 400);
		expect(listPaths()).toHaveLength(2);
	});

	it.each(['pencil', 'pen', undefined] as const)(
		'keeps the segment when the tool changes to %s before the pointer is released',
		(tool) => {
			const { drawing, interaction, press, lift, click, listPaths } = createStage('pen');
			click(100, 100);
			press(200, 100);
			drawing.setTool(tool);

			expect(() => lift(200, 100)).not.toThrow();

			expect(interaction.gesturing).toBe(false);
			expect(listPaths()[0][1].points).toHaveLength(2);
		}
	);

	it('refuses points beyond the height limit and keeps the path usable', () => {
		const { editor, press, lift, click, listPaths } = createStage('pen');
		click(100, 49_900);
		press(200, 50_100);
		lift(200, 50_100);

		expect(listPaths()).toHaveLength(0);
		expect(editor.store.heightProblem).toEqual({ breakpoint: 'wide', limit: 50_000 });

		click(200, 49_950);
		click(300, 50_100);
		expect(listPaths()[0][1].points).toHaveLength(2);
		click(300, 49_900);
		expect(listPaths()[0][1].points).toHaveLength(3);
		expect(editor.store.heightProblem).toBeUndefined();
	});

	it('takes back the held point instead of an earlier change', () => {
		const { editor, drawing, interaction, press, move, lift, click, listPaths } =
			createStage('pen');
		click(100, 100);
		click(200, 100);
		press(300, 200);

		expect(drawing.handleKey(createKey('z', { ctrlKey: true }))).toBe(true);
		move(320, 220);
		expect(() => lift(320, 220)).not.toThrow();

		expect(interaction.gesturing).toBe(false);
		expect(editor.document).toBe(editor.store.committedDocument);
		expect(listPaths()[0][1].points).toHaveLength(2);
	});

	it('drops a held point when its path is undone from elsewhere', () => {
		const { editor, interaction, press, move, lift, click, listPaths } = createStage('pen');
		click(100, 100);
		click(200, 100);
		press(300, 200);
		editor.store.undo();

		expect(() => move(320, 220)).not.toThrow();
		expect(() => lift(320, 220)).not.toThrow();

		expect(interaction.gesturing).toBe(false);
		expect(listPaths()).toHaveLength(0);
	});

	it('continues from the start point after the first segment was undone or cancelled', () => {
		const { editor, interaction, press, click, listPaths } = createStage('pen');
		click(100, 100);
		click(200, 100);
		editor.store.undo();
		click(100, 300);
		expect(listPaths()[0][1]).toMatchObject({ frames: { wide: { y: 100, height: 200 } } });

		editor.store.undo();
		press(300, 100);
		interaction.cancel();
		click(400, 100);
		expect(listPaths()[0][1]).toMatchObject({ frames: { wide: { x: 100, width: 300 } } });
	});

	it('starts anew after the unfinished path was deleted', () => {
		const { editor, drawing, click, listPaths } = createStage('pen');
		click(100, 100);
		click(200, 100);
		const [[id]] = listPaths();
		editor.store.commit({ label: 'Delete', operations: [deleteNode(id)] });

		expect(drawing.start).toBeUndefined();
		click(500, 500);
		click(600, 500);
		expect(listPaths()[0][1]).toMatchObject({ frames: { wide: { x: 500, width: 100 } } });
	});

	it('counts both points of a first segment against the document limit', () => {
		const paths = Object.fromEntries(
			Array.from({ length: 25 }, (_, index) => [`path-${index}`, FULL_PATH])
		);
		paths['path-0'] = { ...FULL_PATH, points: FULL_PATH.points.slice(1) };
		const { drawing, click, listPaths } = createStage('pen', createDocument(paths));
		click(100, 100);
		click(200, 100);

		expect(listPaths()).toHaveLength(25);
		expect(drawing.notice).toMatch(/limit/);
	});
});

describe('pencil', () => {
	it('draws visible strokes after the stroke was removed for the pen', () => {
		const { drawing, press, move, lift, listPaths } = createStage('pen');
		drawing.style = { stroke: undefined, fill: '#facc15' };
		drawing.setTool('pencil');
		press(100, 100);
		move(150, 130);
		lift(200, 100);

		expect(listPaths()[0][1].stroke).toEqual(DEFAULT_STROKE);
		drawing.setTool('pen');
		expect(drawing.toolStyle.stroke).toBeUndefined();
	});
});

describe('point editing', () => {
	function createEditedLine() {
		const stage = createStage('pen');
		stage.click(100, 100);
		stage.click(300, 100);
		stage.drawing.finishPen();
		stage.drawing.startEdit(stage.listPaths()[0][0]);
		return stage;
	}

	it('selects no other point after an added point was undone', () => {
		const { editor, drawing, click, listPaths } = createEditedLine();
		click(200, 100);
		expect(drawing.pointIndex).toBe(1);

		editor.store.undo();

		expect(drawing.pointIndex).toBeUndefined();
		expect(drawing.handleKey(createKey('Delete'))).toBe(false);
		expect(listPaths()[0][1].points).toHaveLength(2);
		editor.store.redo();
		expect(drawing.pointIndex).toBe(1);
	});

	it('selects no other point after adding a point was cancelled', () => {
		const { drawing, interaction, press } = createEditedLine();
		press(200, 100);

		interaction.cancel();

		expect(drawing.pointIndex).toBeUndefined();
	});
});

describe('CanvasInteraction', () => {
	it('accepts new gestures after a pointer tool failed', () => {
		const { interaction, press, lift } = createStage('pen');
		const tool: PointerTool = {
			active: true,
			press: () => true,
			drag: () => {},
			release: vi.fn(() => {
				throw new Error('release failed');
			}),
			cancel: () => {},
			hover: () => {}
		};
		interaction.pointerTools = [tool];
		press(10, 10);

		expect(() => lift(10, 10)).toThrow('release failed');
		expect(interaction.gesturing).toBe(false);
	});
});
