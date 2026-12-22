// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type {
	ArticleDocument,
	ConnectorNode,
	DocumentNode,
	Frame,
	Frames,
	NodeId
} from '#lib/features/documents/types.ts';
import { deleteSelection, duplicateSelection, shiftSelectedLayers } from '../canvas/actions.ts';
import { CanvasEditor } from '../canvas/canvas-editor.svelte.ts';
import { groupNodes, ungroupNodes } from '../canvas/grouping.ts';
import { CanvasInteraction } from '../canvas/interaction.svelte.ts';
import { checkDocument } from '../checks/diagnostics.ts';
import { describeNode } from '../elements/registry.ts';
import {
	changeRoute,
	changeSide,
	changeStrokes,
	listEndTargets,
	reattachConnector,
	swapDirection
} from './connector-actions.ts';
import { deleteNodes } from './connections.ts';
import { ConnectorTool } from './connector-tool.svelte.ts';

const LINK: ConnectorNode = {
	type: 'connector',
	from: { node: 'a' },
	to: { node: 'b' },
	stroke: { color: '#112233', width: 2 },
	z: 1
};

function createShape(x: number, z: number): DocumentNode {
	const frame: Frame = { x, y: 100, width: 100, height: 100, z };
	return { type: 'shape', shape: 'rectangle', fill: '#336699', frames: { wide: frame } };
}

function createDocument(link?: ConnectorNode): ArticleDocument {
	const nodes: Record<NodeId, DocumentNode> = {
		backdrop: {
			type: 'shape',
			shape: 'rectangle',
			fill: '#ffffff',
			frames: { wide: { x: 0, y: 0, width: 1200, height: 800, z: 0 } }
		},
		a: createShape(100, 2),
		b: createShape(500, 3),
		c: createShape(900, 4),
		...(link ? { link } : {})
	};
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

function measureFrames(editor: CanvasEditor) {
	const rects = new Map(
		Object.entries(editor.document.nodes).flatMap(([id, node]) => {
			const frame = (node.frames as Frames | undefined)?.wide;
			return frame ? [[id, frame] as const] : [];
		})
	);
	editor.measurement = { ...editor.measurement, rects };
}

function createEvent(x: number, y: number): PointerEvent {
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

function createStage(document = createDocument()) {
	const editor = new CanvasEditor(document);
	measureFrames(editor);
	const tool: ConnectorTool = new ConnectorTool(editor, () => tool.setEnabled(false));
	const interaction = new CanvasInteraction(editor, () => []);
	interaction.pointerTools = [tool];
	const element = {
		getBoundingClientRect: () => ({ left: 0, top: 0 }),
		setPointerCapture: () => {}
	} as unknown as HTMLElement;
	const press = (x: number, y: number) => interaction.pointerDown(createEvent(x, y), element);
	const move = (x: number, y: number) => interaction.pointerMove(createEvent(x, y), element);
	const lift = (x: number, y: number) => interaction.pointerUp(createEvent(x, y), element);
	return { editor, tool, interaction, press, move, lift };
}

function listConnectors(document: ArticleDocument): [NodeId, ConnectorNode][] {
	return Object.entries(document.nodes).filter(
		(entry): entry is [NodeId, ConnectorNode] => entry[1].type === 'connector'
	);
}

describe('creating connectors', () => {
	it('connects two elements with one drag that a single undo takes back', () => {
		const { editor, tool, press, move, lift } = createStage();
		const before = editor.document;
		tool.setEnabled(true);
		press(150, 150);
		move(400, 150);
		expect(tool.preview).toBeDefined();
		move(500, 150);
		lift(500, 150);

		const [[id, connector]] = listConnectors(editor.document);
		expect(connector).toMatchObject({
			from: { node: 'a' },
			to: { node: 'b', side: 'left' },
			end: 'arrow'
		});
		expect(editor.selectedIds).toEqual([id]);
		expect(tool.active).toBe(false);
		expect(editor.stackingOrder).toEqual(['backdrop', id, 'a', 'b', 'c']);
		editor.store.undo();
		expect(editor.document).toEqual(before);
	});

	it('also connects with two clicks', () => {
		const { editor, tool, press, lift } = createStage();
		tool.setEnabled(true);
		press(150, 150);
		lift(150, 150);
		press(550, 150);
		lift(550, 150);
		expect(listConnectors(editor.document)).toHaveLength(1);
	});

	it('creates nothing when the drag is cancelled or ends on its own start', () => {
		const { editor, tool, interaction, press, move, lift } = createStage();
		const before = editor.document;
		tool.setEnabled(true);
		press(150, 150);
		move(500, 150);
		expect(interaction.cancel()).toBe(true);
		lift(500, 150);
		press(150, 150);
		move(170, 170);
		lift(170, 170);
		expect(tool.preview).toBeUndefined();
		expect(editor.document).toBe(before);
	});
});

describe('selected connectors', () => {
	it('is hit on its line and not next to it', () => {
		const { interaction } = createStage(createDocument(LINK));
		expect(interaction.hitTest({ x: 350, y: 153 })).toBe('link');
		expect(interaction.hitTest({ x: 350, y: 170 })).toBe('backdrop');
	});

	it('moves an end to the side of another element', () => {
		const { editor, press, move, lift } = createStage(createDocument(LINK));
		editor.selection.replace(['link']);
		press(500, 150);
		move(700, 150);
		move(900, 150);
		lift(900, 150);
		expect(editor.document.nodes.link).toMatchObject({
			from: { node: 'a' },
			to: { node: 'c', side: 'left' }
		});
		press(900, 150);
		move(700, 400);
		lift(700, 400);
		expect(editor.document.nodes.link.to).toEqual({ node: 'backdrop' });
	});

	it('moves an end without a pointer to any element but its own other end', () => {
		const { editor } = createStage(createDocument({ ...LINK, to: { node: 'b', side: 'top' } }));
		expect(listEndTargets(editor, 'link', 'to')).toEqual(['backdrop', 'b', 'c']);
		expect(listEndTargets(editor, 'link', 'from')).toEqual(['backdrop', 'a', 'c']);
		editor.store.commit(reattachConnector(editor.document, 'link', 'to', { id: 'c' }));
		expect(editor.document.nodes.link).toMatchObject({ from: { node: 'a' }, to: { node: 'c' } });
		expect(editor.document.nodes.link.to).not.toHaveProperty('side');
		editor.store.undo();
		expect(editor.document.nodes.link.to).toEqual({ node: 'b', side: 'top' });
	});

	it('can still be deleted where it cannot be drawn', () => {
		const { editor } = createStage(createDocument(LINK));
		editor.breakpoint = 'compact';
		editor.selection.replace(['link']);
		expect(editor.connectors.size).toBe(0);
		expect(editor.selectedIds).toEqual(['link']);
	});

	it('takes part in the layer order', () => {
		const { editor } = createStage(createDocument(LINK));
		editor.selection.replace(['link']);
		shiftSelectedLayers(editor, 'front');
		expect(editor.stackingOrder.at(-1)).toBe('link');
		shiftSelectedLayers(editor, 'back');
		expect(editor.stackingOrder[0]).toBe('link');
	});

	it('is named after the elements it joins', () => {
		const document = createDocument(LINK);
		expect(describeNode(document.nodes.link, document)).toBe('Rectangle → Rectangle');
	});
});

describe('keeping connectors intact', () => {
	it('deletes connectors with an element they join and restores both with one undo', () => {
		const { editor } = createStage(createDocument(LINK));
		const before = editor.document;
		editor.selection.replace(['b']);
		deleteSelection(editor);
		expect(editor.document.nodes).not.toHaveProperty('link');
		editor.store.undo();
		expect(editor.document).toEqual(before);
	});

	it('duplicates a connector only between copies of both elements', () => {
		const { editor } = createStage(createDocument(LINK));
		editor.selection.replace(['a', 'b', 'link']);
		duplicateSelection(editor);
		const copy = listConnectors(editor.document).find(([id]) => id !== 'link')![1];
		const originals = ['a', 'b'];
		expect(originals).not.toContain(copy.from.node);
		expect(originals).not.toContain(copy.to.node);
		expect(editor.document.nodes).toHaveProperty(copy.from.node);
		expect(editor.document.nodes).toHaveProperty(copy.to.node);

		editor.store.undo();
		editor.selection.replace(['a', 'link']);
		duplicateSelection(editor);
		expect(listConnectors(editor.document)).toHaveLength(1);
	});

	it('keeps the line where it is through grouping and ungrouping', () => {
		const { editor } = createStage(createDocument(LINK));
		const drawn = editor.connectors.get('link')!;
		editor.store.commit({
			label: 'Group',
			operations: groupNodes(editor.document, ['a', 'b'], 'group')
		});
		expect(editor.document.nodes.group.children).toContain('link');
		editor.store.commit({
			label: 'Ungroup',
			operations: ungroupNodes(editor.document, ['group'], () => 'backdrop')
		});
		expect(editor.connectors.get('link')?.points).toEqual(drawn.points);
		expect(editor.stackingOrder).toEqual(['backdrop', 'link', 'a', 'b', 'c']);
	});

	it('keeps connectors to the content of a dissolved group and drops those to the group', () => {
		const { editor } = createStage(createDocument());
		editor.store.commit({
			label: 'Group',
			operations: groupNodes(editor.document, ['a', 'b'], 'group')
		});
		const { nodes } = editor.document;
		const document: ArticleDocument = {
			...editor.document,
			nodes: {
				...nodes,
				article: {
					...nodes.article,
					children: [...(nodes.article.children as NodeId[]), 'inner', 'outer']
				},
				inner: { ...LINK, from: { node: 'c' }, to: { node: 'a' } },
				outer: { ...LINK, from: { node: 'c' }, to: { node: 'group' } }
			}
		};
		const dissolved = new CanvasEditor(document);
		dissolved.store.commit({
			label: 'Ungroup',
			operations: ungroupNodes(document, ['group'], () => 'backdrop')
		});
		expect(dissolved.document.nodes).toHaveProperty('inner');
		expect(dissolved.document.nodes).not.toHaveProperty('outer');
		expect(dissolved.connectors.get('inner')).toBeDefined();
	});

	it('names no node twice when an element is deleted together with its connector', () => {
		const operations = deleteNodes(createDocument(LINK), ['a', 'link', 'b']);
		expect(operations.map(({ nodeId }) => nodeId).sort()).toEqual(['a', 'b', 'link']);
	});
});

describe('changing connectors', () => {
	it('stores no defaults and keeps unknown fields', () => {
		const document = createDocument({
			...LINK,
			route: 'curve',
			from: { node: 'a', side: 'top', note: 'kept' },
			stroke: { ...LINK.stroke, line: 'dashed', note: 'kept' }
		});
		const editor = new CanvasEditor(document);
		editor.store.commit(changeRoute(editor.document, ['link'], undefined));
		editor.store.commit(changeSide(editor.document, ['link'], 'from', undefined));
		editor.store.commit(changeStrokes(editor.document, new Map([['link', { line: undefined }]])));
		editor.store.commit(swapDirection(editor.document, ['link']));
		expect(editor.document.nodes.link).toStrictEqual({
			type: 'connector',
			from: { node: 'b' },
			to: { node: 'a', note: 'kept' },
			stroke: { color: '#112233', width: 2, note: 'kept' },
			z: 1
		});
	});
});

describe('checks', () => {
	it('mentions a connector that a free layout cannot draw', () => {
		const document = createDocument(LINK);
		const describeIssues = (checked: ArticleDocument) =>
			checkDocument(checked)
				.filter(({ nodeId }) => nodeId === 'link')
				.map(({ severity, breakpoint }) => ({ severity, breakpoint }));
		expect(describeIssues(document)).toEqual([]);
		const unplaced = { ...document.nodes.b, frames: undefined };
		const broken = { ...document, nodes: { ...document.nodes, b: unplaced } };
		expect(describeIssues(broken)).toEqual([{ severity: 'info', breakpoint: 'wide' }]);
	});
});
