// SPDX-License-Identifier: AGPL-3.0-only

import { NodeSelection, TextSelection } from 'prosemirror-state';
import { afterEach, describe, expect, it } from 'vitest';
import type { TextBlock } from '#lib/features/documents/types.ts';
import { TextEditor, type TextEditTarget } from './text-editor.svelte.ts';

const RENDER_TIMEOUT_MS = 10_000;
const CITATION_ID = '01a28861-0000-7000-8000-00000000a002';
const SOURCE_ID = '01a28861-0000-7000-8000-00000000a003';

const BLOCKS: TextBlock[] = [
	{
		id: '01a28861-0000-7000-8000-00000000a001',
		type: 'paragraph',
		content: [
			{ type: 'text', text: 'Fact' },
			{ type: 'citation', id: CITATION_ID, sources: [SOURCE_ID] },
			{ type: 'math', tex: 'x^2' },
			{ type: 'widget' }
		]
	}
];

let editor: TextEditor | undefined;
let mountPoint: HTMLElement | undefined;
let nextId = 0;
let refusals: string[] = [];
const CONTENT_ITEM_BUDGET = 3;

const DOCUMENT_IDENTITY = 'account/article:one';

function openEditor(target: TextEditTarget, documentIdentity = DOCUMENT_IDENTITY): TextEditor {
	mountPoint = document.body.appendChild(document.createElement('div'));
	editor = new TextEditor({
		mount: mountPoint,
		target,
		labelCitation: () => '1',
		documentIdentities: () => [documentIdentity],
		createId: () => `01a28861-0000-7000-8000-${String((nextId += 1)).padStart(12, '0')}`,
		contentItemBudget: CONTENT_ITEM_BUDGET,
		onRefused: (problem) => refusals.push(problem.kind),
		onChange: () => {},
		onFinish: () => {}
	});
	return editor;
}

function readBlocks(opened: TextEditor): TextBlock[] {
	const result = opened.read();
	if (result.kind !== 'changed' || result.field !== 'blocks') throw new Error(result.kind);
	return result.value;
}

function copyAndPasteAtEnd(opened: TextEditor, from: number, to: number) {
	const { dom } = opened.view.serializeForClipboard(opened.state.doc.slice(from, to));
	const end = opened.state.doc.resolve(opened.state.doc.content.size - 1);
	opened.view.dispatch(opened.state.tr.setSelection(TextSelection.near(end, -1)));
	opened.view.pasteHTML(dom.innerHTML);
}

afterEach(() => {
	editor?.destroy();
	mountPoint?.remove();
	editor = undefined;
	refusals = [];
});

describe('text editor clipboard', () => {
	it('turns pasted tabs and line breaks into spaces and paragraphs', () => {
		const opened = openEditor({ kind: 'text', blocks: [] });
		opened.view.pasteText('one\ttwo\nthree');
		expect(readBlocks(opened)).toMatchObject([
			{ content: [{ text: 'one two' }] },
			{ content: [{ text: 'three' }] }
		]);
	});

	it('keeps single-line text on one line when pasting into a heading', () => {
		const opened = openEditor({ kind: 'heading', content: [] });
		opened.view.pasteText('one\ttwo\nthree');
		expect(opened.state.doc.textContent).toBe('one two three');
	});

	it('mints new ids and drops unknown content when text is copied inside the editor', () => {
		const opened = openEditor({ kind: 'text', blocks: BLOCKS });
		const paragraphEnd = opened.state.doc.firstChild!.nodeSize - 1;
		copyAndPasteAtEnd(opened, 1, paragraphEnd);
		const [paragraph] = readBlocks(opened);
		const content = paragraph.content as { type: string; id?: string; text?: string }[];
		const citations = content.filter(({ type }) => type === 'citation');
		expect(content.filter(({ type }) => type === 'math')).toHaveLength(2);
		expect(content.filter(({ type }) => type === 'widget')).toHaveLength(1);
		expect(citations).toHaveLength(2);
		expect(new Set(citations.map(({ id }) => id)).size).toBe(2);
		expect(content.some(({ text }) => text?.includes('['))).toBe(false);
	});

	it('gives pasted blocks new ids and drops citations of another document', () => {
		const blocks: TextBlock[] = [
			BLOCKS[0],
			{
				id: '01a28861-0000-7000-8000-00000000a004',
				type: 'list',
				ordered: false,
				items: [{ id: '01a28861-0000-7000-8000-00000000a005', content: [] }]
			}
		];
		const source = openEditor({ kind: 'text', blocks }, 'account/article:two');
		const { dom } = source.view.serializeForClipboard(source.state.doc.slice(0));
		source.destroy();
		mountPoint?.remove();
		const target = openEditor({ kind: 'text', blocks: [] });
		const foreign = dom.innerHTML;
		target.view.pasteHTML(foreign);
		const pasted = readBlocks(target);
		const json = JSON.stringify(pasted);
		expect(json).not.toContain('citation');
		expect(json).not.toContain('a001');
		expect(json).not.toContain('a004');
		expect(json).not.toContain('a005');
		expect(pasted.length).toBeGreaterThan(1);
	});

	it('keeps only formulas of studio markup copied before a reload', () => {
		const blocks = [...BLOCKS, { id: CITATION_ID.replace('a002', 'a009'), type: 'verse' }];
		const source = openEditor({ kind: 'text', blocks });
		const { dom } = source.view.serializeForClipboard(source.state.doc.slice(0));
		source.destroy();
		mountPoint?.remove();
		const opened = openEditor({ kind: 'text', blocks: [] });
		opened.view.pasteHTML(
			dom.innerHTML.replace(/data-studio-origin="[^"]*"/g, 'data-studio-origin="old"')
		);
		const json = JSON.stringify(readBlocks(opened));
		expect(json).toContain('Fact');
		expect(json).toContain('{"type":"math","tex":"x^2"}');
		expect(json).not.toMatch(/citation|widget|quote|\[1\]|Unknown content/);
	});

	it('copies formulas as TeX in plain text', () => {
		const opened = openEditor({ kind: 'text', blocks: BLOCKS });
		const { text } = opened.view.serializeForClipboard(opened.state.doc.slice(0));
		expect(text).toBe('Factx^2');
	});

	it('inserts and edits a formula and keeps its unknown fields', async () => {
		const existing = { type: 'math', tex: 'x', origin: 'imported' };
		const opened = openEditor({
			kind: 'heading',
			content: [{ type: 'text', text: 'Root a+b ' }, existing]
		});
		const { doc } = opened.state;
		opened.view.dispatch(opened.state.tr.setSelection(TextSelection.create(doc, 5, 8)));
		opened.requestMath();
		expect(opened.mathDraft).toEqual({ tex: 'a+b', alt: '' });
		opened.changeMath({ tex: '\\sqrt{a+b}', alt: ' root ' });
		opened.applyMath();
		opened.view.dispatch(opened.state.tr.setSelection(NodeSelection.create(opened.state.doc, 7)));
		opened.requestMath();
		opened.changeMath({ tex: 'y', alt: '' });
		expect(opened.read()).toEqual({
			kind: 'changed',
			field: 'content',
			value: [
				{ type: 'text', text: 'Root ' },
				{ type: 'math', tex: '\\sqrt{a+b}', alt: 'root' },
				{ type: 'text', text: ' ' },
				{ ...existing, tex: 'y' }
			]
		});
		opened.closeMath();
		await expect
			.poll(() => opened.view.dom.querySelectorAll('.studio-math math'), {
				timeout: RENDER_TIMEOUT_MS
			})
			.toHaveLength(2);
	});

	it('refuses a formula beyond the limit', () => {
		const opened = openEditor({ kind: 'heading', content: [{ type: 'text', text: 'Root' }] });
		opened.requestMath();
		opened.changeMath({ tex: 'x'.repeat(2001), alt: '' });
		opened.applyMath();
		expect(refusals).toEqual(['inlineFormula']);
		expect(opened.mathDraft).toBeDefined();
		opened.closeMath();
		expect(opened.read()).toEqual({ kind: 'unchanged' });
	});

	it('keeps citation ids when content is moved by dragging', () => {
		const opened = openEditor({ kind: 'text', blocks: BLOCKS });
		const paragraphEnd = opened.state.doc.firstChild!.nodeSize - 1;
		const slice = opened.state.doc.slice(1, paragraphEnd);
		const { dom } = opened.view.serializeForClipboard(slice);
		opened.view.dispatch(opened.state.tr.delete(1, paragraphEnd));
		opened.view.dragging = { slice, move: true };
		opened.view.pasteHTML(dom.innerHTML);
		expect(opened.read()).toEqual({ kind: 'unchanged' });
	});

	it('never creates citations or unknown nodes from foreign html', () => {
		const opened = openEditor({ kind: 'text', blocks: [] });
		const data = JSON.stringify({ type: 'citation', id: CITATION_ID, sources: [SOURCE_ID] });
		opened.view.pasteHTML(
			`<p>a<sup data-studio-citation data-studio-origin="guess" data-studio-data='${data}'>[1]</sup>` +
				`<span data-studio-math data-studio-data='{"type":"math","tex":""}'>y</span>` +
				`<span data-studio-opaque-inline data-studio-data='{"type":"math"}'>x</span></p>`
		);
		const [paragraph] = readBlocks(opened);
		expect((paragraph.content as { type: string }[]).every(({ type }) => type === 'text')).toBe(
			true
		);
	});

	it('refuses pasted text beyond the document limits and keeps the edit', () => {
		const opened = openEditor({ kind: 'text', blocks: [] });
		opened.view.pasteText('one\ntwo');
		opened.view.pasteText('three\nfour\nfive');
		opened.view.pasteText('x'.repeat(100_001));
		expect(refusals).toEqual(['items', 'text']);
		expect(readBlocks(opened)).toMatchObject([
			{ content: [{ text: 'one' }] },
			{ content: [{ text: 'two' }] }
		]);
	});

	it('refuses more formatted parts in a heading than the core allows', () => {
		const opened = openEditor({ kind: 'heading', content: [] });
		opened.view.pasteHTML('<b>a</b>b'.repeat(5_001));
		expect(refusals).toEqual(['inline']);
		expect(opened.state.doc.childCount).toBe(0);
	});
});

describe('quotes in the text editor', () => {
	const PARAGRAPH: TextBlock = {
		id: '01a28861-0000-7000-8000-00000000a010',
		type: 'paragraph',
		content: [{ type: 'text', text: 'Know thyself' }]
	};

	function press(opened: TextEditor, key: string, options: KeyboardEventInit = {}) {
		opened.view.dom.dispatchEvent(
			new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true, ...options })
		);
	}

	it('are written with their attribution and left with Enter', () => {
		const opened = openEditor({ kind: 'text', blocks: [PARAGRAPH] });
		opened.focusAt(undefined);
		opened.toggleQuote();
		press(opened, 'Enter');
		opened.view.dispatch(opened.state.tr.insertText('Delphi'));
		press(opened, 'Enter');
		opened.view.dispatch(opened.state.tr.insertText('After'));
		expect(readBlocks(opened)).toMatchObject([
			{
				id: PARAGRAPH.id,
				type: 'quote',
				content: [{ text: 'Know thyself' }],
				attribution: [{ text: 'Delphi' }]
			},
			{ type: 'paragraph', content: [{ text: 'After' }] }
		]);
	});

	it('become paragraphs again with Backspace at their start', () => {
		const opened = openEditor({ kind: 'text', blocks: [{ ...PARAGRAPH, type: 'quote' }] });
		opened.view.dispatch(opened.state.tr.setSelection(TextSelection.create(opened.state.doc, 2)));
		press(opened, 'Backspace');
		expect(readBlocks(opened)).toEqual([PARAGRAPH]);
	});

	it('keep their attribution when they are copied', () => {
		const quote: TextBlock = {
			...PARAGRAPH,
			type: 'quote',
			attribution: [{ type: 'text', text: 'Delphi' }]
		};
		const opened = openEditor({ kind: 'text', blocks: [PARAGRAPH, quote] });
		const { dom } = opened.view.serializeForClipboard(
			opened.state.doc.slice(opened.state.doc.child(0).nodeSize, opened.state.doc.content.size)
		);
		opened.view.dispatch(
			opened.state.tr.setSelection(TextSelection.create(opened.state.doc, 1, 13))
		);
		opened.view.pasteHTML(dom.innerHTML);
		const [pasted, kept] = readBlocks(opened);
		expect(pasted).toMatchObject({ type: 'quote', attribution: [{ text: 'Delphi' }] });
		expect(pasted.id).not.toBe(quote.id);
		expect(kept).toEqual(quote);
	});
});
