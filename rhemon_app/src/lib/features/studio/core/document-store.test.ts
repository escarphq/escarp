// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import {
	deleteNode,
	insertNode,
	setFrame,
	setNodeField,
	setSource,
	type Transaction
} from '#lib/features/documents/operations.ts';
import type {
	ArticleDocument,
	Breakpoint,
	DocumentNode,
	Frame,
	Frames
} from '#lib/features/documents/types.ts';
import { findCanvas } from './document-height.ts';
import { DocumentStore } from './document-store.svelte.ts';

const TITLE_FRAME: Frame = { x: 60, y: 60, width: 600, height: 40, z: 0 };
const BODY_FRAME: Frame = { x: 60, y: 700, width: 600, height: 200, z: 1 };

function shape(frames: Frames): DocumentNode {
	return { type: 'shape', shape: 'rectangle', fill: '#112233', frames };
}

function createStore(
	height = 1000,
	body: Frame = BODY_FRAME,
	type: 'article' | 'profile' = 'article'
): DocumentStore {
	const document: ArticleDocument = {
		schema: 1,
		root: 'root',
		nodes: {
			root: {
				type,
				children: ['title', 'body'],
				layouts: { wide: { mode: 'free', width: 1000, height } }
			},
			title: { type: 'heading', content: [], frames: { wide: TITLE_FRAME } },
			body: shape({ wide: body })
		},
		sources: {}
	};
	return new DocumentStore(document);
}

function moveBody(y: number, frame: Frame = BODY_FRAME): Transaction {
	return { label: 'Move', operations: [setFrame('body', 'wide', { ...frame, y })] };
}

function measure(store: DocumentStore, breakpoint: Breakpoint = 'wide'): number | undefined {
	return findCanvas(store.document, 'root', breakpoint)?.height;
}

describe('document height', () => {
	it('grows and shrinks with the elements and keeps the space below them', () => {
		const store = createStore();

		store.commit(moveBody(1500));
		expect(measure(store)).toBe(1800);

		store.commit(moveBody(1200));
		expect(measure(store)).toBe(1500);

		store.commit(moveBody(100));
		expect(measure(store)).toBe(1000);
	});

	it('keeps at most the larger of the top inset and a moderate space', () => {
		const store = createStore(1000, { ...BODY_FRAME, y: 100 });

		store.commit(moveBody(1500));

		expect(measure(store)).toBe(1700 + 120);
	});

	it('ends flush with elements that already touched the end', () => {
		const store = createStore(900);

		store.commit(moveBody(1500));

		expect(measure(store)).toBe(1700);
	});

	it('restores the previous height with every undo', () => {
		const store = createStore();
		const { document } = store;

		store.commit(moveBody(1500));
		const changed = store.document;
		store.undo();
		expect(store.document).toEqual(document);
		expect(measure(store)).toBe(1000);

		store.redo();
		expect(store.document).toEqual(changed);
		expect(measure(store)).toBe(1800);
	});

	it('grows during a gesture but only shrinks when it ends', () => {
		const store = createStore();
		store.commit(moveBody(1500));

		store.preview(moveBody(1600));
		expect(measure(store)).toBe(1900);
		store.preview(moveBody(100));
		expect(measure(store)).toBe(1800);

		store.commit(moveBody(100));
		expect(measure(store)).toBe(1000);
	});

	it('lets elements end exactly at the stored height', () => {
		const store = createStore();

		store.commit(moveBody(800));

		expect(measure(store)).toBe(1000);
	});

	it('leaves the space alone when nothing moves down', () => {
		const store = createStore();

		store.commit({
			label: 'Insert',
			operations: [insertNode('root', 2, 'new', shape({ wide: { ...TITLE_FRAME, y: 300 } }))]
		});

		expect(store.document.nodes.root.layouts).toEqual({
			wide: { mode: 'free', width: 1000, height: 1000 }
		});
	});
});

describe('height limit', () => {
	it('accepts changes up to the limit and refuses anything beyond it', () => {
		const store = createStore();

		expect(store.commit(moveBody(49_800))).toBe(true);
		expect(measure(store)).toBe(50_000);
		const { document } = store;

		expect(store.commit(moveBody(49_801))).toBe(false);
		expect(store.document).toBe(document);
		expect(store.heightProblem).toEqual({ breakpoint: 'wide', limit: 50_000 });

		expect(store.commit(moveBody(49_000))).toBe(true);
		expect(store.heightProblem).toBeUndefined();
	});

	it('uses the lower limit for profiles', () => {
		const store = createStore(1000, BODY_FRAME, 'profile');

		expect(store.commit(moveBody(19_801))).toBe(false);
		expect(store.heightProblem).toEqual({ breakpoint: 'wide', limit: 20_000 });
	});

	it('shows the last reachable state of a gesture and keeps the notice after it', () => {
		const store = createStore();

		expect(store.preview(moveBody(49_000))).toBe(true);
		const shown = store.document;
		expect(store.preview(moveBody(60_000))).toBe(false);
		expect(store.document).toBe(shown);

		expect(store.commit(moveBody(49_000))).toBe(true);
		expect(store.heightProblem).toEqual({ breakpoint: 'wide', limit: 50_000 });
	});

	it('drops the notice of a gesture that changed nothing with the next change', () => {
		const store = createStore();

		expect(store.preview(moveBody(60_000))).toBe(false);
		expect(store.commit(moveBody(500))).toBe(true);

		expect(store.heightProblem).toBeUndefined();
	});

	it('lets existing taller documents shrink but not grow', () => {
		const store = createStore(1000, { ...BODY_FRAME, y: 60_000 });

		expect(store.commit(moveBody(60_001))).toBe(false);
		expect(store.commit(moveBody(58_000))).toBe(true);
		store.undo();
		expect(measure(store)).toBe(60_200);
	});
});

describe('document limits', () => {
	function nestGroup(depth: number): Transaction {
		const parent = depth === 1 ? 'root' : `group-${depth - 1}`;
		return {
			label: 'Group',
			operations: [insertNode(parent, 0, `group-${depth}`, { type: 'group', children: [] })]
		};
	}

	it('refuses nesting beyond the tree depth and reports it', () => {
		const store = createStore();
		for (let depth = 1; depth <= 31; depth += 1) expect(store.commit(nestGroup(depth))).toBe(true);
		const { document } = store;

		expect(store.commit(nestGroup(32))).toBe(false);
		expect(store.document).toBe(document);
		expect(store.limitProblem?.kind).toBe('depth');

		store.undo();
		expect(store.commit(nestGroup(31))).toBe(true);
		expect(store.limitProblem).toBeUndefined();
	});

	it('refuses layer numbers outside the range of the core', () => {
		const store = createStore();

		expect(store.commit(moveBody(700, { ...BODY_FRAME, z: 10_000 }))).toBe(true);
		expect(store.commit(moveBody(700, { ...BODY_FRAME, z: 10_001 }))).toBe(false);
		expect(store.limitProblem?.kind).toBe('layers');
	});

	it('refuses more sources than a document may hold', () => {
		const csl = { type: 'book', title: 'Rocks' };
		const sources = Object.fromEntries(
			Array.from({ length: 4_999 }, (_, index) => [`source-${index}`, { csl }])
		);
		const store = new DocumentStore({ ...createStore().document, sources });
		const add = (id: string) => ({ label: 'Cite', operations: [setSource(id, { csl })] });

		expect(store.commit(add('last'))).toBe(true);
		expect(store.commit(add('one-too-many'))).toBe(false);
		expect(store.limitProblem?.kind).toBe('sources');
	});

	it('refuses more elements than a document may hold but still lets it shrink', () => {
		const store = createStore();
		const nodes = Object.fromEntries(
			Array.from({ length: 9_996 }, (_, index) => [`filler-${index}`, shape({})])
		);
		const crowded = new DocumentStore({
			...store.document,
			nodes: { ...store.document.nodes, ...nodes }
		});
		const insert = (id: string) => ({
			label: 'Insert',
			operations: [insertNode('root', 0, id, shape({}))]
		});

		expect(crowded.commit(insert('last'))).toBe(true);
		expect(crowded.commit(insert('one-too-many'))).toBe(false);
		expect(crowded.limitProblem?.kind).toBe('nodes');
		expect(crowded.commit({ label: 'Delete', operations: [deleteNode('last')] })).toBe(true);

		const { nodes: crowdedNodes } = crowded.document;
		const root = crowdedNodes.root;
		const overfull = new DocumentStore({
			...crowded.document,
			nodes: {
				...crowdedNodes,
				root: { ...root, children: [...(root.children as string[]), 'extra', 'spare'] },
				extra: shape({}),
				spare: shape({})
			}
		});
		const replaceTwoByOne = {
			label: 'Replace',
			operations: [
				insertNode('root', 0, 'one', shape({})),
				deleteNode('extra'),
				deleteNode('spare')
			]
		};
		expect(overfull.commit(replaceTwoByOne)).toBe(true);
	});

	it('refuses more drawing points than a document may hold', () => {
		const store = createStore();
		const points = (count: number) => Array.from({ length: count }, (_, x) => ({ x, y: 0 }));
		const drawing = (id: string, count: number): Transaction => ({
			label: 'Draw',
			operations: [insertNode('root', 0, id, { type: 'path', points: points(count) })]
		});
		for (let index = 0; index < 25; index += 1) {
			expect(store.commit(drawing(`path-${index}`, 2_000))).toBe(true);
		}
		expect(store.commit(drawing('one-too-many', 2))).toBe(false);
		expect(store.limitProblem?.kind).toBe('pathPoints');
	});

	it('refuses text runs and paragraph counts beyond the limits', () => {
		const store = createStore();
		const longRun = [{ type: 'text', text: 'a'.repeat(100_001) }];

		expect(
			store.commit({ label: 'Edit', operations: [setNodeField('title', 'content', longRun)] })
		).toBe(false);
		expect(store.limitProblem?.kind).toBe('text');

		const paragraphs = (count: number) =>
			Array.from({ length: count }, (_, index) => ({
				id: `block-${index}`,
				type: 'paragraph',
				content: []
			}));
		const setBlocks = (id: string, count: number): Transaction => ({
			label: 'Edit',
			operations: [setNodeField(id, 'blocks', paragraphs(count))]
		});
		const insertText = insertNode('root', 0, 'full', { type: 'text', blocks: paragraphs(50_000) });
		expect(store.commit({ label: 'Insert', operations: [insertText] })).toBe(true);
		expect(
			store.commit({
				label: 'Insert',
				operations: [insertNode('root', 0, 'more', { type: 'text', blocks: paragraphs(1) })]
			})
		).toBe(false);
		expect(store.limitProblem?.kind).toBe('items');
		expect(store.commit(setBlocks('full', 10))).toBe(true);
	});
});
