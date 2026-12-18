// SPDX-License-Identifier: AGPL-3.0-only

import { EditorState, TextSelection } from 'prosemirror-state';
import { describe, expect, it } from 'vitest';
import type { ArticleDocument, TextBlock } from '#lib/features/documents/types.ts';
import graniteDocument from '#lib/fixtures/documents/granite.json';
import lakeBaikalDocument from '#lib/fixtures/documents/lake-baikal.json';
import {
	createHeadingDocument,
	createTextDocument,
	readInlines,
	readTextBlocks
} from './convert.ts';
import { headingSchema, textSchema } from './schema.ts';

const FIXTURES: readonly ArticleDocument[] = [graniteDocument, lakeBaikalDocument];

const labelCitation = () => '1';

function createIds() {
	let next = 0;
	return () => `00000000-0000-7000-8000-${String((next += 1)).padStart(12, '0')}`;
}

const UNKNOWN_BLOCKS: TextBlock[] = [
	{
		id: '01a28861-0000-7000-8000-00000000a001',
		type: 'paragraph',
		align: 'center',
		content: [
			{ type: 'text', text: 'Plain ' },
			{
				type: 'text',
				text: 'linked',
				marks: [
					{ type: 'strong', weight: 'heavy' },
					{ type: 'link', href: 'https://example.org/', title: 'Example' },
					{ type: 'highlight', color: 'yellow' }
				]
			},
			{ type: 'text', text: ' and annotated', lang: 'de' },
			{ type: 'math', tex: 'x^2' },
			{
				type: 'citation',
				id: '01a28861-0000-7000-8000-00000000a002',
				sources: ['01a28861-0000-7000-8000-00000000a003'],
				locator: 'p. 4'
			}
		]
	},
	{ id: '01a28861-0000-7000-8000-00000000a004', type: 'quote', text: 'Unknown block' },
	{
		id: '01a28861-0000-7000-8000-00000000a005',
		type: 'list',
		ordered: true,
		start: 3,
		items: [
			{ id: '01a28861-0000-7000-8000-00000000a006', content: [{ type: 'text', text: 'One' }] },
			{
				id: '01a28861-0000-7000-8000-00000000a007',
				content: [{ type: 'text', text: 'Two' }],
				checked: true
			}
		]
	}
];

function listTextBlocks(document: ArticleDocument): TextBlock[][] {
	return Object.values(document.nodes).flatMap((node) =>
		node.type === 'text' ? [node.blocks as TextBlock[]] : []
	);
}

function listHeadingContents(document: ArticleDocument): unknown[] {
	return Object.values(document.nodes).flatMap((node) =>
		node.type === 'heading' ? [node.content] : []
	);
}

function appendText(state: EditorState, position: number, text: string): EditorState {
	return state.apply(state.tr.insertText(text, position));
}

describe('text conversion', () => {
	it('keeps every fixture block identical when nothing changed', () => {
		for (const blocks of FIXTURES.flatMap(listTextBlocks)) {
			const document = createTextDocument(textSchema, blocks, labelCitation);
			const read = readTextBlocks(document, document, blocks, createIds());
			expect(read).toHaveLength(blocks.length);
			read.forEach((block, index) => expect(block).toBe(blocks[index]));
		}
	});

	it('converts fixture text and headings back without losing anything', () => {
		const empty = textSchema.nodes.doc.create(null, textSchema.nodes.paragraph.create());
		for (const blocks of FIXTURES.flatMap(listTextBlocks)) {
			const document = createTextDocument(textSchema, blocks, labelCitation);
			expect(readTextBlocks(document, empty, [], createIds())).toEqual(blocks);
		}
		for (const content of FIXTURES.flatMap(listHeadingContents)) {
			const document = createHeadingDocument(headingSchema, content, labelCitation);
			expect(readInlines(document)).toEqual(content);
		}
	});

	it('preserves unknown blocks, inlines, marks and fields in an edited block', () => {
		const document = createTextDocument(textSchema, UNKNOWN_BLOCKS, labelCitation);
		const state = appendText(EditorState.create({ doc: document }), 1, 'Very ');
		const read = readTextBlocks(state.doc, document, UNKNOWN_BLOCKS, createIds());

		expect(read[0]).toEqual({
			...UNKNOWN_BLOCKS[0],
			content: [
				{ type: 'text', text: 'Very Plain ' },
				...(UNKNOWN_BLOCKS[0] as { content: unknown[] }).content.slice(1)
			]
		});
		expect(read[1]).toBe(UNKNOWN_BLOCKS[1]);
		expect(read[2]).toBe(UNKNOWN_BLOCKS[2]);
	});

	it('gives split blocks and list items fresh ids', () => {
		const document = createTextDocument(textSchema, UNKNOWN_BLOCKS, labelCitation);
		const initial = EditorState.create({ doc: document });
		const listItemEnd = document.content.size - 2;
		const state = initial.apply(
			initial.tr.setSelection(TextSelection.create(document, listItemEnd)).split(listItemEnd)
		);
		const read = readTextBlocks(state.doc, document, UNKNOWN_BLOCKS, createIds());
		const items = (read[2] as { items: { id: string; content: unknown[] }[] }).items;

		expect(items.map((item) => item.id)).toEqual([
			'01a28861-0000-7000-8000-00000000a006',
			'01a28861-0000-7000-8000-00000000a007',
			'00000000-0000-7000-8000-000000000001'
		]);
		expect(items[2].content).toEqual([]);
	});

	it('creates a paragraph for text without blocks', () => {
		const document = createTextDocument(textSchema, [], labelCitation);
		expect(document.childCount).toBe(1);
		expect(document.firstChild?.type.name).toBe('paragraph');
	});
});
