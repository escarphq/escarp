// SPDX-License-Identifier: AGPL-3.0-only

import { Fragment, type Node as EditorNode, type Slice } from 'prosemirror-model';
import { describe, expect, it } from 'vitest';
import type { TextBlock } from '#lib/features/documents/types.ts';
import { createTextDocument } from './convert.ts';
import { sanitizePastedSlice, type PasteMode } from './paste.ts';
import { textSchema } from './schema.ts';

const IDENTITY = 'account/article:one';
const SOURCE_ID = '01a28861-0000-7000-8000-00000000a003';

const BLOCKS: TextBlock[] = [
	{
		id: 'paragraph-id',
		type: 'paragraph',
		content: [
			{ type: 'text', text: 'Fact' },
			{ type: 'citation', id: 'paragraph-citation', sources: [SOURCE_ID] },
			{ type: 'math', tex: 'x^2', alt: 'x squared', origin: 'imported' },
			{ type: 'widget' },
			{ type: 'redaction' }
		]
	},
	{
		id: 'list-id',
		type: 'list',
		ordered: false,
		items: [{ id: 'item-id', content: [{ type: 'citation', id: 'item-citation', sources: [] }] }]
	},
	{ id: 'verse-id', type: 'verse' }
];

function createIds() {
	let next = 0;
	return () => `fresh-${(next += 1)}`;
}

function createSlice(identity: string | null): Slice {
	const document = createTextDocument(textSchema, BLOCKS, () => '3');
	const stamped = textSchema.nodes.doc.create(
		null,
		document.children.map((block) => stampCitations(block, identity))
	);
	return stamped.slice(0, stamped.content.size);
}

function stampCitations(node: EditorNode, identity: string | null): EditorNode {
	if (node.type.name === 'citation') {
		return node.type.create({ ...node.attrs, identity }, null, node.marks);
	}
	if (node.isLeaf) return node;
	const children: EditorNode[] = [];
	node.forEach((child) => children.push(stampCitations(child, identity)));
	return node.copy(Fragment.fromArray(children));
}

function paste(identity: string | null, mode: PasteMode): EditorNode[] {
	const slice = sanitizePastedSlice(createSlice(identity), {
		createId: createIds(),
		identities: [IDENTITY],
		mode
	});
	return Array.from({ length: slice.content.childCount }, (_, index) => slice.content.child(index));
}

function listNodes(nodes: readonly EditorNode[], name: string): EditorNode[] {
	const found: EditorNode[] = [];
	for (const node of nodes) {
		node.descendants((child) => {
			if (child.type.name === name) found.push(child);
		});
		if (node.type.name === name) found.push(node);
	}
	return found;
}

function listBlockIds(nodes: readonly EditorNode[]): unknown[] {
	return ['paragraph', 'list', 'listItem'].flatMap((name) =>
		listNodes(nodes, name).map((node): unknown => node.attrs.id)
	);
}

describe('pasted slices', () => {
	it('drops citations that come from another document', () => {
		for (const identity of ['account/article:two', 'account/draft:two', null]) {
			expect(listNodes(paste(identity, 'clipboard'), 'citation')).toHaveLength(0);
		}
	});

	it('treats any shared name of the document as the same document', () => {
		const copied = `account/draft:one ${IDENTITY}`;
		expect(listNodes(paste(copied, 'clipboard'), 'citation')).toHaveLength(2);
	});

	it('keeps the sources of citations from the same document under fresh ids', () => {
		const citations = listNodes(paste(IDENTITY, 'clipboard'), 'citation');
		const data = citations.map(
			(citation) => citation.attrs.data as { id: string; sources: string[] }
		);
		expect(data.map(({ sources }) => sources)).toEqual([[SOURCE_ID], []]);
		expect(data.every(({ id }) => id.startsWith('fresh-'))).toBe(true);
		expect(new Set(data.map(({ id }) => id)).size).toBe(2);
		expect(citations[0].attrs).toMatchObject({ label: '3', identity: null });
	});

	it('keeps citation ids when content is moved', () => {
		const citations = listNodes(paste(IDENTITY, 'move'), 'citation');
		expect(citations.map((citation) => (citation.attrs.data as { id: string }).id)).toEqual([
			'paragraph-citation',
			'item-citation'
		]);
	});

	it('drops unknown content when it is copied and keeps it when it is moved', () => {
		for (const mode of ['clipboard', 'dragCopy'] as const) {
			const nodes = paste(IDENTITY, mode);
			expect(listNodes(nodes, 'opaqueInline')).toHaveLength(0);
			expect(listNodes(nodes, 'opaqueBlock')).toHaveLength(0);
		}
		const moved = paste(IDENTITY, 'move');
		expect(listNodes(moved, 'opaqueInline')).toHaveLength(1);
		expect(listNodes(moved, 'opaqueBlock')).toHaveLength(1);
	});

	it('copies formulas without unknown fields and moves them unchanged', () => {
		const formula = { type: 'math', tex: 'x^2', alt: 'x squared' };
		const readFormulas = (mode: PasteMode) =>
			listNodes(paste(null, mode), 'math').map((node): unknown => node.attrs.data);

		expect(readFormulas('clipboard')).toEqual([formula]);
		expect(readFormulas('dragCopy')).toEqual([formula]);
		expect(readFormulas('move')).toEqual([{ ...formula, origin: 'imported' }]);
	});

	it('drops removed-content markers when copied and keeps them when moved', () => {
		for (const mode of ['clipboard', 'dragCopy'] as const) {
			expect(listNodes(paste(IDENTITY, mode), 'redaction')).toHaveLength(0);
		}
		expect(listNodes(paste(IDENTITY, 'move'), 'redaction')).toHaveLength(1);
	});

	it('gives copied paragraphs, lists and items fresh ids and keeps them when moved', () => {
		const original = ['paragraph-id', 'list-id', 'item-id'];
		const moved = listBlockIds(paste(IDENTITY, 'move'));
		expect(moved).toEqual(original);
		for (const mode of ['clipboard', 'dragCopy'] as const) {
			const copied = listBlockIds(paste(IDENTITY, mode));
			expect(copied).toHaveLength(3);
			expect(copied.filter((id) => original.includes(id as string))).toEqual([]);
			expect(new Set(copied).size).toBe(3);
		}
	});

	it('keeps citations of the editor itself when they are copied by dragging', () => {
		expect(listNodes(paste(null, 'dragCopy'), 'citation')).toHaveLength(2);
	});
});
