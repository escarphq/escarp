// SPDX-License-Identifier: AGPL-3.0-only

import { EditorState, TextSelection } from 'prosemirror-state';
import { describe, expect, it } from 'vitest';
import type { ArticleDocument, TextBlock } from '#lib/features/documents/types.ts';
import graniteDocument from '#lib/fixtures/documents/granite.json';
import lakeBaikalDocument from '#lib/fixtures/documents/lake-baikal.json';
import redactionDocument from '#lib/fixtures/documents/redaction-markers.json';
import {
	createHeadingDocument,
	createTextDocument,
	IdRegistry,
	readInlines,
	readTextBlocks
} from './convert.ts';
import { toggleList, toggleQuote } from './commands.ts';
import { headingSchema, textSchema } from './schema.ts';

const FIXTURES: readonly ArticleDocument[] = [
	graniteDocument,
	lakeBaikalDocument,
	redactionDocument as ArticleDocument
];

const labelCitation = () => '1';

const PARAGRAPH_ID = '01a28861-0000-7000-8000-00000000b001';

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
			{ type: 'math', tex: 'x^2', alt: 'x squared', origin: 'imported' },
			{ type: 'math', tex: '' },
			{ type: 'widget', size: 2 },
			{
				type: 'citation',
				id: '01a28861-0000-7000-8000-00000000a002',
				sources: ['01a28861-0000-7000-8000-00000000a003'],
				locator: 'p. 4'
			}
		]
	},
	{ id: '01a28861-0000-7000-8000-00000000a004', type: 'verse', text: 'Unknown block' },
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
			expect(readInlines(document, new IdRegistry(createIds()))).toEqual(content);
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

	it('replaces control characters in text runs with spaces', () => {
		const blocks: TextBlock[] = [
			{ id: PARAGRAPH_ID, type: 'paragraph', content: [{ type: 'text', text: 'a\tb\nc\u0085d' }] }
		];
		const document = createTextDocument(textSchema, blocks, labelCitation);
		const read = readTextBlocks(
			document,
			document.type.create(null, textSchema.nodes.paragraph.create()),
			[],
			createIds()
		);
		expect(read).toEqual([
			{ id: PARAGRAPH_ID, type: 'paragraph', content: [{ type: 'text', text: 'a b c d' }] }
		]);
	});

	it('drops links the server would reject and keeps their text', () => {
		const link = (href: string) => ({ type: 'link', href });
		const blocks: TextBlock[] = [
			{
				id: PARAGRAPH_ID,
				type: 'paragraph',
				content: [
					{ type: 'text', text: 'bad', marks: [link('javascript:alert(1)')] },
					{ type: 'text', text: 'good', marks: [link('https://example.org/')] }
				]
			}
		];
		const document = createTextDocument(textSchema, blocks, labelCitation);
		const empty = textSchema.nodes.doc.create(null, textSchema.nodes.paragraph.create());
		expect(readTextBlocks(document, empty, [], createIds())).toEqual([
			{
				id: PARAGRAPH_ID,
				type: 'paragraph',
				content: [
					{ type: 'text', text: 'bad' },
					{ type: 'text', text: 'good', marks: [link('https://example.org/')] }
				]
			}
		]);
	});

	it('keeps links the server accepts even if JavaScript treats a character as whitespace', () => {
		const href = 'https://example.org/\uFEFFpath';
		const blocks: TextBlock[] = [
			{
				id: PARAGRAPH_ID,
				type: 'paragraph',
				content: [{ type: 'text', text: 'kept', marks: [{ type: 'link', href }] }]
			}
		];
		const document = createTextDocument(textSchema, blocks, labelCitation);
		const empty = textSchema.nodes.doc.create(null, textSchema.nodes.paragraph.create());
		expect(readTextBlocks(document, empty, [], createIds())).toEqual(blocks);
	});

	it('gives a duplicated citation a fresh id and keeps the first', () => {
		const document = createTextDocument(textSchema, UNKNOWN_BLOCKS, labelCitation);
		const duplicate = textSchema.nodes.doc.create(null, [document.child(0), document.child(0)]);
		const read = readTextBlocks(duplicate, document, UNKNOWN_BLOCKS.slice(0, 1), createIds());
		const citationIds = read.map(
			(block) =>
				(block.content as { type: string; id?: string }[]).find(({ type }) => type === 'citation')
					?.id
		);
		expect(citationIds).toEqual([
			'01a28861-0000-7000-8000-00000000a002',
			'00000000-0000-7000-8000-000000000002'
		]);
		expect(read[0]).toBe(UNKNOWN_BLOCKS[0]);
	});
});

describe('quotes', () => {
	const QUOTE: TextBlock = {
		id: '01a28861-0000-7000-8000-00000000c001',
		type: 'quote',
		mood: 'solemn',
		content: [
			{ type: 'text', text: 'Know thyself' },
			{
				type: 'citation',
				id: '01a28861-0000-7000-8000-00000000c002',
				sources: ['01a28861-0000-7000-8000-00000000a003']
			}
		],
		attribution: [{ type: 'text', text: 'Delphi', marks: [{ type: 'emphasis' }] }]
	};

	function convert(blocks: TextBlock[], change: (state: EditorState) => EditorState) {
		const original = createTextDocument(textSchema, blocks, labelCitation);
		const state = change(EditorState.create({ doc: original }));
		return readTextBlocks(state.doc, original, blocks, createIds());
	}

	it('keep every field when their text changes', () => {
		const blocks = convert([QUOTE], (state) => state.apply(state.tr.insertText('!', 14)));
		expect(blocks).toEqual([
			{
				...QUOTE,
				content: [{ type: 'text', text: 'Know thyself!' }, (QUOTE.content as unknown[])[1]]
			}
		]);
	});

	it('lose an attribution that was emptied', () => {
		const { attribution: _, ...rest } = QUOTE;
		const blocks = convert([QUOTE], (state) => {
			const attribution = state.doc.child(0).child(1);
			const start = 1 + state.doc.child(0).child(0).nodeSize + 1;
			return state.apply(state.tr.delete(start, start + attribution.content.size));
		});
		expect(blocks).toEqual([rest]);
	});

	it('come from paragraphs and turn back into paragraphs without losing text', () => {
		const paragraph: TextBlock = {
			id: PARAGRAPH_ID,
			type: 'paragraph',
			content: [{ type: 'text', text: 'Know thyself' }]
		};
		const run = (state: EditorState) => {
			let next = state;
			toggleQuote(state, (transaction) => (next = state.apply(transaction)));
			return next;
		};
		expect(convert([paragraph], run)).toEqual([{ ...paragraph, type: 'quote' }]);
		expect(convert([paragraph], (state) => run(run(state)))).toEqual([paragraph]);
		expect(convert([QUOTE], run)).toMatchObject([
			{ id: QUOTE.id, type: 'paragraph', content: QUOTE.content },
			{ type: 'paragraph', content: QUOTE.attribution }
		]);
	});

	it('are left alone by list commands', () => {
		const state = EditorState.create({
			doc: createTextDocument(textSchema, [QUOTE], labelCitation)
		});
		expect(toggleList('bulleted')(state)).toBe(false);
	});
});
