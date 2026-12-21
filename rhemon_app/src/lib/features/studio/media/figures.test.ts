// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { ArticleDocument, NodeId } from '#lib/features/documents/types.ts';
import { CanvasEditor } from '../canvas/canvas-editor.svelte.ts';
import { replaceFigureMedia } from '../inspector/inspector-actions.ts';
import { createMedia, mediaId } from './fake-media.ts';
import { CREDIT_HEIGHT, findFigureSpot, fitFigure, insertFigure } from './figures.ts';

const MEDIA = createMedia(1);

function createDocument(): ArticleDocument {
	return {
		schema: 1,
		root: 'article',
		nodes: {
			article: {
				type: 'article',
				children: ['title', 'free', 'row'],
				layouts: {
					wide: { mode: 'free', width: 1200, height: 900 },
					compact: { mode: 'free', width: 360, height: 900 }
				}
			},
			title: {
				type: 'heading',
				content: [{ type: 'text', text: 'Granite' }],
				frames: {
					wide: { x: 64, y: 64, width: 600, height: 72, z: 0 },
					compact: { x: 16, y: 16, width: 328, height: 72, z: 0 }
				}
			},
			free: {
				type: 'group',
				children: [],
				layouts: { wide: { mode: 'free', width: 400, height: 200 } },
				frames: {
					wide: { x: 64, y: 200, width: 400, height: 200, z: 1 },
					compact: { x: 16, y: 100, width: 328, height: 200, z: 1 }
				}
			},
			row: {
				type: 'group',
				children: [],
				layouts: { wide: { mode: 'auto', direction: 'row', gap: 8 } },
				frames: {
					wide: { x: 64, y: 500, width: 400, height: 200, z: 2 },
					compact: { x: 16, y: 400, width: 328, height: 200, z: 2 }
				}
			}
		},
		sources: {}
	};
}

function insert(editor: CanvasEditor, target: Parameters<typeof insertFigure>[2]): NodeId {
	const id = insertFigure(editor, MEDIA, target, () => 'figure');
	if (id === undefined) throw new Error('Nothing was inserted');
	return id;
}

describe('fitFigure', () => {
	it('keeps the proportions and reserves space for the credit', () => {
		const size = fitFigure({ width: 1600, height: 900 }, { width: 1200, height: Infinity });
		expect(size).toEqual({ width: 640, height: 360 + CREDIT_HEIGHT });
	});

	it('stays inside narrow and low containers', () => {
		expect(fitFigure({ width: 1600, height: 900 }, { width: 320, height: Infinity }).width).toBe(
			320
		);
		const low = fitFigure({ width: 1600, height: 900 }, { width: 400, height: 200 });
		expect(low.height).toBeLessThanOrEqual(200);
	});
});

describe('insertFigure', () => {
	it('centers the image on the drop point and places it for every canvas', () => {
		const editor = new CanvasEditor(createDocument());
		const spot = findFigureSpot(editor, { x: 600, y: 400 });
		if (!spot) throw new Error('The canvas is editable');
		const { nodes } = (insert(editor, spot), editor.store.committedDocument);

		expect(nodes.figure).toMatchObject({ type: 'figure', media: mediaId(1), alt: '' });
		expect(nodes.figure.frames).toEqual({
			wide: { x: 280, y: 208, width: 640, height: 384, z: 3 },
			compact: { x: 16, y: 624, width: 328, height: 209, z: 3 }
		});
		expect(nodes.article.children).toEqual(['title', 'free', 'row', 'figure']);
	});

	it('inserts into the group that is being edited', () => {
		const editor = new CanvasEditor(createDocument());
		editor.enterScope('free');
		const spot = findFigureSpot(editor, { x: 50, y: 100 });
		if (!spot) throw new Error('The group is editable');
		const { nodes } = (insert(editor, spot), editor.store.committedDocument);

		expect(nodes.free.children).toEqual(['figure']);
		expect(nodes.figure.frames).toHaveProperty('wide.x', 0);
		expect(nodes.figure.frames).not.toHaveProperty('compact');
	});

	it('appends to groups with an auto layout without frames', () => {
		const editor = new CanvasEditor(createDocument());
		editor.enterScope('row');
		expect(findFigureSpot(editor, { x: 0, y: 0 })).toBeUndefined();
		const { nodes } = (insert(editor, editor.scope), editor.store.committedDocument);

		expect(nodes.row.children).toEqual(['figure']);
		expect(nodes.figure).not.toHaveProperty('frames');
	});

	it('falls back to the article when the target group was deleted', () => {
		const editor = new CanvasEditor(createDocument());
		insert(editor, 'deleted');
		const { nodes } = editor.store.committedDocument;
		expect(nodes.article.children).toContain('figure');
		expect(nodes.figure.frames).toHaveProperty('wide');
	});

	it('is undone in one step', () => {
		const document = createDocument();
		const editor = new CanvasEditor(document);
		insert(editor, 'article');
		editor.store.undo();
		expect(editor.store.committedDocument).toEqual(document);
		editor.store.redo();
		expect(editor.store.committedDocument.nodes.figure).toBeDefined();
	});
});

describe('replaceFigureMedia', () => {
	it('drops the alternative text of the previous image in one step', () => {
		const document = createDocument();
		document.nodes.photo = { type: 'figure', media: mediaId(2), alt: 'A quarry' };
		document.nodes.article = {
			...document.nodes.article,
			children: ['title', 'free', 'row', 'photo']
		};
		const editor = new CanvasEditor(document);

		replaceFigureMedia(editor, 'photo', mediaId(1));
		expect(editor.document.nodes.photo).toMatchObject({ media: mediaId(1), alt: '' });
		editor.store.undo();
		expect(editor.document.nodes.photo).toMatchObject({ media: mediaId(2), alt: 'A quarry' });
	});

	it('removes the crop of the previous image and keeps the fit', () => {
		const document = createDocument();
		document.nodes.photo = {
			type: 'figure',
			media: mediaId(2),
			alt: 'A quarry',
			crop: { x: 0.1, y: 0.1, width: 0.5, height: 0.5 },
			fit: 'contain'
		};
		document.nodes.article = {
			...document.nodes.article,
			children: ['title', 'free', 'row', 'photo']
		};
		const editor = new CanvasEditor(document);

		replaceFigureMedia(editor, 'photo', mediaId(1));
		expect(editor.document.nodes.photo).toMatchObject({ media: mediaId(1), fit: 'contain' });
		expect(editor.document.nodes.photo.crop).toBeUndefined();
		editor.store.undo();
		expect(editor.document.nodes.photo.crop).toBeDefined();
	});
});
