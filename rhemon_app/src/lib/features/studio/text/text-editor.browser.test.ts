// SPDX-License-Identifier: AGPL-3.0-only

import { TextSelection } from 'prosemirror-state';
import { afterEach, describe, expect, it } from 'vitest';
import type { TextBlock } from '#lib/features/documents/types.ts';
import { TextEditor, type TextEditTarget } from './text-editor.svelte.ts';

const CITATION_ID = '01a28861-0000-7000-8000-00000000a002';
const SOURCE_ID = '01a28861-0000-7000-8000-00000000a003';

const BLOCKS: TextBlock[] = [
	{
		id: '01a28861-0000-7000-8000-00000000a001',
		type: 'paragraph',
		content: [
			{ type: 'text', text: 'Fact' },
			{ type: 'citation', id: CITATION_ID, sources: [SOURCE_ID] },
			{ type: 'math', tex: 'x^2' }
		]
	}
];

let editor: TextEditor | undefined;
let mountPoint: HTMLElement | undefined;
let nextId = 0;
let refusals: string[] = [];
const CONTENT_ITEM_BUDGET = 3;

function openEditor(target: TextEditTarget): TextEditor {
	mountPoint = document.body.appendChild(document.createElement('div'));
	editor = new TextEditor({
		mount: mountPoint,
		target,
		labelCitation: () => '1',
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

	it('keeps citations and unknown inlines when text is copied inside the editor', () => {
		const opened = openEditor({ kind: 'text', blocks: BLOCKS });
		const paragraphEnd = opened.state.doc.firstChild!.nodeSize - 1;
		copyAndPasteAtEnd(opened, 1, paragraphEnd);
		const [paragraph] = readBlocks(opened);
		const content = paragraph.content as { type: string; id?: string; text?: string }[];
		const citations = content.filter(({ type }) => type === 'citation');
		expect(content.filter(({ type }) => type === 'math')).toHaveLength(2);
		expect(citations).toHaveLength(2);
		expect(new Set(citations.map(({ id }) => id)).size).toBe(2);
		expect(content.some(({ text }) => text?.includes('['))).toBe(false);
	});

	it('drops unknown content pasted into another element', () => {
		const source = openEditor({ kind: 'text', blocks: BLOCKS });
		const paragraphEnd = source.state.doc.firstChild!.nodeSize - 1;
		const { dom } = source.view.serializeForClipboard(source.state.doc.slice(1, paragraphEnd));
		source.destroy();
		mountPoint?.remove();
		const opened = openEditor({ kind: 'text', blocks: [] });
		opened.view.pasteHTML(dom.innerHTML);
		const types = (readBlocks(opened)[0].content as { type: string }[]).map(({ type }) => type);
		expect(types).toEqual(['text', 'citation']);
	});

	it('keeps unknown content that the element already contains', () => {
		const source = openEditor({ kind: 'text', blocks: BLOCKS });
		const paragraphEnd = source.state.doc.firstChild!.nodeSize - 1;
		const { dom } = source.view.serializeForClipboard(source.state.doc.slice(1, paragraphEnd));
		source.destroy();
		mountPoint?.remove();
		const opened = openEditor({ kind: 'text', blocks: BLOCKS });
		opened.view.pasteHTML(dom.innerHTML);
		const content = readBlocks(opened)[0].content as { type: string }[];
		expect(content.filter(({ type }) => type === 'math')).toHaveLength(2);
	});

	it('drops studio markup copied before a reload instead of pasting its text', () => {
		const blocks = [...BLOCKS, { id: CITATION_ID.replace('a002', 'a009'), type: 'quote' }];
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
		expect(json).not.toMatch(/citation|math|quote|\[1\]|Unknown content/);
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
