// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { applyTransaction } from '#lib/features/documents/operations.ts';
import type {
	ArticleDocument,
	DocumentNode,
	Frame,
	Frames,
	NodeId
} from '#lib/features/documents/types.ts';
import { buildDocumentTree } from '#lib/features/documents/tree.ts';
import {
	describeSectionDuplicateBlocker,
	duplicateSection,
	findEnclosingSection
} from './section-duplicate.ts';

function frame(y: number, height: number, z: number, x = 100): { frames: Frames } {
	return { frames: { wide: { x, y, width: 400, height, z } } };
}

function heading(text: string, y: number, z: number): DocumentNode {
	return { type: 'heading', content: [{ type: 'text', text }], ...frame(y, 40, z) };
}

function paragraph(id: string, text: string, y: number, z: number): DocumentNode {
	return {
		type: 'text',
		blocks: [{ id, type: 'paragraph', content: [{ type: 'text', text }] }],
		...frame(y, 100, z)
	};
}

function createDocument(): ArticleDocument {
	return {
		schema: 1,
		root: 'article',
		nodes: {
			article: {
				type: 'article',
				children: ['title', 'first', 'outside', 'second', 'side'],
				layouts: { wide: { mode: 'free', width: 1200, height: 800 } }
			},
			title: heading('Granite', 20, 1),
			first: { type: 'section', children: ['first-heading', 'story', 'mark', 'box', 'inside'] },
			'first-heading': heading('Quarry', 100, 2),
			story: paragraph('story-block', 'Cut stone.', 150, 3),
			mark: { type: 'shape', shape: 'ellipse', fill: '#336699', ...frame(150, 100, 4, 600) },
			box: {
				type: 'group',
				children: ['caption'],
				layouts: { wide: { mode: 'free', width: 400, height: 80 } },
				...frame(260, 80, 5)
			},
			caption: {
				type: 'text',
				blocks: [{ id: 'caption-block', type: 'paragraph', content: [] }],
				frames: { wide: { x: 0, y: 0, width: 400, height: 80, z: 0 } }
			},
			inside: {
				type: 'connector',
				from: { node: 'story' },
				to: { node: 'mark' },
				stroke: { color: '#112233', width: 2 },
				z: 6
			},
			outside: {
				type: 'connector',
				from: { node: 'story' },
				to: { node: 'later' },
				stroke: { color: '#112233', width: 2 }
			},
			second: { type: 'section', children: ['second-heading', 'later'] },
			'second-heading': heading('River', 400, 7),
			later: paragraph('later-block', 'Water.', 450, 8),
			side: { type: 'shape', shape: 'rectangle', fill: '#eeeeee', ...frame(120, 400, 0, 1000) }
		},
		sources: {}
	};
}

function counter() {
	let next = 0;
	return () => `copy-${++next}`;
}

function wideFrame(document: ArticleDocument, id: NodeId): Frame {
	return (document.nodes[id].frames as Frames).wide!;
}

describe('duplicateSection', () => {
	it('places a copy with new ids right after the section and moves what follows', () => {
		const document = createDocument();
		const { operations, copies } = duplicateSection(document, 'first', counter());
		const { document: next } = applyTransaction(document, { label: 'Duplicate', operations });
		const copy = (id: NodeId) => copies.get(id)!;
		const shift = 340 - 100 + 24;

		expect(next.nodes.article.children).toEqual([
			'title',
			'first',
			copy('first'),
			'outside',
			'second',
			'side'
		]);
		expect(next.nodes[copy('first')].children).toEqual(
			['first-heading', 'story', 'mark', 'box', 'inside'].map(copy)
		);
		expect(copies.has('outside')).toBe(false);
		expect(next.nodes[copy('inside')]).toMatchObject({
			from: { node: copy('story') },
			to: { node: copy('mark') }
		});
		expect(wideFrame(next, copy('story')).y).toBe(150 + shift);
		expect(wideFrame(next, copy('box')).y).toBe(260 + shift);
		expect(wideFrame(next, copy('caption'))).toEqual(wideFrame(document, 'caption'));
		expect(wideFrame(next, 'second-heading').y).toBe(400 + shift);
		expect(wideFrame(next, 'later').y).toBe(450 + shift);
		expect(wideFrame(next, 'title')).toEqual(wideFrame(document, 'title'));
		expect(wideFrame(next, 'side')).toEqual(wideFrame(document, 'side'));
		expect(next.nodes[copy('story')]).toMatchObject({
			blocks: [{ content: [{ type: 'text', text: 'Cut stone.' }] }]
		});
		expect((next.nodes[copy('story')].blocks as { id: string }[])[0].id).not.toBe('story-block');
		const copiedLayers = ['first-heading', 'story', 'mark', 'box'].map(
			(id) => wideFrame(next, copy(id)).z
		);
		expect(Math.min(...copiedLayers)).toBeGreaterThan(8);
		expect(next.nodes[copy('inside')].z).toBeGreaterThan(Math.max(...copiedLayers));
	});

	it('finds the section around a selection and refuses content it cannot copy', () => {
		const document = createDocument();
		const tree = buildDocumentTree(document);

		expect(findEnclosingSection(document, tree, ['story', 'caption'])).toBe('first');
		expect(findEnclosingSection(document, tree, ['story', 'later'])).toBeUndefined();
		expect(describeSectionDuplicateBlocker(document, 'first')).toBeUndefined();
		expect(describeSectionDuplicateBlocker(document, 'story')).toMatch(/in a section/);

		const unknown = {
			...document,
			nodes: { ...document.nodes, mark: { ...document.nodes.mark, sparkle: true } }
		};
		expect(describeSectionDuplicateBlocker(unknown, 'first')).toMatch(/cannot be duplicated/);
	});
});
