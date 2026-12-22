// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import {
	applyOperation,
	applyTransaction,
	deleteNode,
	insertNode,
	moveNode,
	OperationError,
	setFrame,
	setNodeField,
	setSource,
	type Transaction
} from './operations.ts';
import type { ArticleDocument } from './types.ts';

function createDocument(): ArticleDocument {
	return {
		schema: 1,
		root: 'article',
		nodes: {
			article: {
				type: 'article',
				children: ['title', 'lead', 'history', 'timeline', 'backdrop'],
				layouts: { wide: { mode: 'free', width: 1200, height: 1600 } }
			},
			title: {
				type: 'heading',
				content: [{ type: 'text', text: 'Granite' }],
				frames: { wide: { x: 0, y: 0, width: 600, height: 72, z: 1 } }
			},
			lead: {
				type: 'text',
				blocks: [{ id: 'lead-block', type: 'poem', verses: ['a'] }],
				frames: { wide: { x: 0, y: 80, width: 600, height: 300, z: 1, blur: 3 } },
				annotation: { kept: true }
			},
			history: { type: 'section', children: ['history-heading', 'history-text'] },
			'history-heading': {
				type: 'heading',
				content: [],
				frames: { wide: { x: 0, y: 400, width: 600, height: 48, z: 1 } }
			},
			'history-text': {
				type: 'text',
				blocks: [],
				frames: { wide: { x: 0, y: 460, width: 600, height: 200, z: 1 } }
			},
			timeline: {
				type: 'timeline',
				events: [{ year: 1900 }],
				frames: { wide: { x: 700, y: 0, width: 300, height: 600, z: 2 } }
			},
			backdrop: {
				type: 'shape',
				shape: 'rectangle',
				fill: '#c2410c',
				frames: { wide: { x: 0, y: 0, width: 1200, height: 400, z: 0 } }
			}
		},
		sources: {},
		future: { kept: true }
	};
}

function roundTrip(document: ArticleDocument, transaction: Transaction) {
	const applied = applyTransaction(document, transaction);
	const restored = applyTransaction(applied.document, applied.inverse);
	return { applied, restored: restored.document };
}

describe('setFrame', () => {
	it('replaces one frame and keeps unknown frame fields of the new frame', () => {
		const document = createDocument();
		const frame = { x: 10, y: 90, width: 500, height: 300, z: 1, blur: 3 };
		const { document: next } = applyOperation(document, setFrame('lead', 'wide', frame));

		expect(next.nodes.lead.frames).toEqual({ wide: frame });
		expect(next.nodes.lead.annotation).toEqual({ kept: true });
		expect(next.nodes.title).toBe(document.nodes.title);
		expect(document.nodes.lead).toEqual(createDocument().nodes.lead);
	});

	it('removes the frames field when the last frame is removed and restores it on undo', () => {
		const document = createDocument();
		const { applied, restored } = roundTrip(document, {
			label: 'Remove frame',
			operations: [setFrame('title', 'wide', undefined)]
		});

		expect(Object.hasOwn(applied.document.nodes.title, 'frames')).toBe(false);
		expect(restored).toEqual(document);
	});

	it('changes frames of unknown node types without touching their fields', () => {
		const document = createDocument();
		const { applied, restored } = roundTrip(document, {
			label: 'Move timeline',
			operations: [setFrame('timeline', 'wide', { x: 720, y: 0, width: 300, height: 600, z: 2 })]
		});

		expect(applied.document.nodes.timeline.events).toEqual([{ year: 1900 }]);
		expect(restored).toEqual(document);
	});
});

describe('setNodeField', () => {
	it('sets and restores a field', () => {
		const document = createDocument();
		const { applied, restored } = roundTrip(document, {
			label: 'Change fill',
			operations: [setNodeField('backdrop', 'fill', '#000000')]
		});

		expect(applied.document.nodes.backdrop.fill).toBe('#000000');
		expect(restored).toEqual(document);
	});

	it('sets layer names, locks and palettes and keeps them through other edits', () => {
		const document = createDocument();
		const palette = [{ id: 'swatch', color: '#c2410c', name: 'Rust' }];
		const layouts = {
			wide: { mode: 'free', width: 1200, height: 1600, columnGrid: { count: 12, gutter: 24 } }
		};
		const { applied, restored } = roundTrip(document, {
			label: 'Name and lock',
			operations: [
				setNodeField('backdrop', 'name', 'Backdrop'),
				setNodeField('backdrop', 'locked', true),
				setNodeField('article', 'palette', palette),
				setNodeField('article', 'layouts', layouts),
				setFrame('backdrop', 'wide', { x: 10, y: 0, width: 1200, height: 400, z: 0 }),
				setNodeField('article', 'style', { radius: 4 })
			]
		});

		expect(applied.document.nodes.backdrop).toMatchObject({ name: 'Backdrop', locked: true });
		expect(applied.document.nodes.article).toMatchObject({ palette, layouts });
		expect(restored).toEqual(document);
	});

	it('refuses structural fields', () => {
		expect(() => applyOperation(createDocument(), setNodeField('history', 'children', []))).toThrow(
			OperationError
		);
	});
});

describe('insertNode', () => {
	it('inserts a node at a position and removes it on undo', () => {
		const document = createDocument();
		const shape = {
			type: 'shape',
			shape: 'ellipse',
			fill: '#ffffff',
			frames: { wide: { x: 1, y: 2, width: 3, height: 4, z: 5 } }
		};
		const { applied, restored } = roundTrip(document, {
			label: 'Insert ellipse',
			operations: [insertNode('article', 1, 'dot', shape)]
		});

		expect(applied.document.nodes.article.children).toEqual([
			'title',
			'dot',
			'lead',
			'history',
			'timeline',
			'backdrop'
		]);
		expect(applied.document.nodes.dot).toEqual(shape);
		expect(restored).toEqual(document);
	});

	it('rejects existing identifiers and invalid positions', () => {
		const document = createDocument();
		const node = { type: 'shape', shape: 'ellipse', fill: '#ffffff' };

		expect(() => applyOperation(document, insertNode('article', 0, 'lead', node))).toThrow(
			OperationError
		);
		expect(() => applyOperation(document, insertNode('article', 9, 'dot', node))).toThrow(
			OperationError
		);
		expect(() => applyOperation(document, insertNode('lead', 0, 'dot', node))).toThrow(
			OperationError
		);
	});
});

describe('deleteNode', () => {
	it('removes a subtree and restores it at the same position', () => {
		const document = createDocument();
		const { applied, restored } = roundTrip(document, {
			label: 'Delete section',
			operations: [deleteNode('history')]
		});

		expect(applied.document.nodes.article.children).toEqual([
			'title',
			'lead',
			'timeline',
			'backdrop'
		]);
		expect(Object.keys(applied.document.nodes)).not.toContain('history-text');
		expect(restored).toEqual(document);
		expect(restored.nodes.article.children).toEqual(document.nodes.article.children);
	});

	it('restores several deletions in one transaction', () => {
		const document = createDocument();
		const { restored } = roundTrip(document, {
			label: 'Delete elements',
			operations: [deleteNode('lead'), deleteNode('backdrop'), deleteNode('history-text')]
		});

		expect(restored).toEqual(document);
	});

	it('never deletes the root', () => {
		expect(() => applyOperation(createDocument(), deleteNode('article'))).toThrow(OperationError);
	});
});

describe('moveNode', () => {
	it('changes the reading order and restores it', () => {
		const document = createDocument();
		const { applied, restored } = roundTrip(document, {
			label: 'Move text',
			operations: [moveNode('lead', 'history', 2), moveNode('backdrop', 'article', 0)]
		});

		expect(applied.document.nodes.article.children).toEqual([
			'backdrop',
			'title',
			'history',
			'timeline'
		]);
		expect(applied.document.nodes.history.children).toEqual([
			'history-heading',
			'history-text',
			'lead'
		]);
		expect(restored).toEqual(document);
	});

	it('refuses to move a node into its own subtree', () => {
		expect(() => applyOperation(createDocument(), moveNode('history', 'history', 0))).toThrow(
			OperationError
		);
	});
});

describe('applyTransaction', () => {
	it('keeps unknown document fields and leaves the input untouched', () => {
		const document = createDocument();
		const snapshot = structuredClone(document);
		const { document: next } = applyTransaction(document, {
			label: 'Edit',
			operations: [deleteNode('lead'), setNodeField('backdrop', 'fill', '#111111')]
		});

		expect(next.future).toEqual({ kept: true });
		expect(document).toEqual(snapshot);
	});

	it('leaves the input untouched when a later operation fails', () => {
		const document = createDocument();
		const snapshot = structuredClone(document);

		expect(() =>
			applyTransaction(document, {
				label: 'Edit',
				operations: [deleteNode('lead'), moveNode('history-text', 'article', 0), deleteNode('lead')]
			})
		).toThrow(OperationError);
		expect(document).toEqual(snapshot);
	});

	it('treats a node moved into a detached container as detached', () => {
		const document = createDocument();
		document.nodes.loose = { type: 'group', children: [] };

		expect(() =>
			applyTransaction(document, {
				label: 'Move',
				operations: [moveNode('lead', 'loose', 0), deleteNode('lead')]
			})
		).toThrow('Node lead is not attached to the document');
	});

	it('undoes a transaction that moves and deletes in sequence', () => {
		const document = createDocument();
		const { document: next, inverse } = applyTransaction(document, {
			label: 'Rearrange',
			operations: [
				moveNode('history-text', 'article', 0),
				deleteNode('history'),
				moveNode('title', 'article', 3),
				deleteNode('timeline')
			]
		});

		expect(next.nodes.article.children).toEqual(['history-text', 'lead', 'title', 'backdrop']);
		expect(applyTransaction(next, inverse).document).toEqual(document);
	});

	it('labels the inverse like the transaction', () => {
		const { inverse } = applyTransaction(createDocument(), {
			label: 'Delete',
			operations: [deleteNode('lead')]
		});

		expect(inverse.label).toBe('Delete');
	});

	it('adds, replaces and removes a source and undoes each step', () => {
		const document = createDocument();
		const book = { csl: { type: 'book', title: 'Granite' } };
		const added = applyOperation(document, setSource('book', book));
		expect(added.document.sources.book).toBe(book);
		expect(added.document.nodes).toEqual(document.nodes);
		expect(applyOperation(added.document, added.inverse).document).toEqual(document);

		const revised = { csl: { type: 'book', title: 'Granite revised' } };
		const replaced = applyOperation(added.document, setSource('book', revised));
		expect(replaced.document.sources.book).toBe(revised);
		expect(applyOperation(replaced.document, replaced.inverse).document).toEqual(added.document);

		const removed = applyOperation(added.document, setSource('book', undefined));
		expect(Object.hasOwn(removed.document.sources, 'book')).toBe(false);
		expect(applyOperation(removed.document, removed.inverse).document).toEqual(added.document);
	});

	it('leaves the input untouched when it changes a source', () => {
		const document = createDocument();
		const snapshot = structuredClone(document);

		applyOperation(document, setSource('book', { csl: { type: 'book', title: 'Granite' } }));

		expect(document).toEqual(snapshot);
	});

	it('removes a source that is still cited, so undo can always reverse an insertion', () => {
		const document = createDocument();
		document.sources = { book: { csl: { type: 'book', title: 'Granite' } } };
		document.nodes.title.content = [{ type: 'citation', id: 'citation', sources: ['book'] }];

		const { document: next } = applyOperation(document, setSource('book', undefined));

		expect(next.sources).toEqual({});
		expect(next.nodes.title).toBe(document.nodes.title);
	});

	it('refuses to change a redacted source', () => {
		const document = createDocument();
		document.sources = { gone: { redacted: true } };

		expect(() => applyOperation(document, setSource('gone', undefined))).toThrow(OperationError);
		expect(() =>
			applyOperation(document, setSource('gone', { csl: { type: 'book', title: 'Granite' } }))
		).toThrow(OperationError);
	});

	it('does not mistake inherited properties for sources', () => {
		const { inverse } = applyOperation(createDocument(), setSource('constructor', undefined));

		expect(inverse).toEqual(setSource('constructor', undefined));
	});
});
