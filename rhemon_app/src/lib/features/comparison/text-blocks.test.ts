// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { TextOperation, TextSegment } from './api.ts';
import { buildTextBlocks, CONTEXT_LENGTH, type TextBlock } from './text-blocks.ts';

const LONG_TEXT = 'Feldspar and quartz crystals. '.repeat(40);

function text(operation: TextOperation, value: string): TextSegment {
	return { operation, kind: 'text', text: value };
}

function readParts(block: TextBlock): string[] {
	if (block.kind !== 'paragraph') return ['collapsed'];
	return block.paragraph.parts.map((part) => {
		if (part.kind === 'unchanged') return 'hidden';
		return part.segment.kind === 'text' ? part.segment.text : part.segment.kind;
	});
}

function readAllText(blocks: readonly TextBlock[]): string {
	return blocks
		.flatMap((block) => (block.kind === 'paragraph' ? [block.paragraph] : block.paragraphs))
		.map(({ parts }) =>
			parts
				.map((part) => {
					if (part.kind === 'unchanged') return part.text;
					return part.segment.kind === 'text' ? part.segment.text : '';
				})
				.join('')
		)
		.join('\n');
}

describe('buildTextBlocks', () => {
	it('splits the text into paragraphs', () => {
		const blocks = buildTextBlocks([
			text('equal', 'Granite is '),
			text('insert', 'hard'),
			text('equal', '.\nIt is old.')
		]);

		expect(blocks.map(readParts)).toEqual([['Granite is ', 'hard', '.'], ['It is old.']]);
	});

	it('shortens long unchanged stretches around a change without losing text', () => {
		const segments = [text('equal', LONG_TEXT), text('insert', 'new '), text('equal', LONG_TEXT)];

		const blocks = buildTextBlocks(segments);

		const parts = readParts(blocks[0]);
		expect(parts.filter((part) => part === 'hidden')).toHaveLength(2);
		expect(parts).toContain('new ');
		expect(Math.max(...parts.map((part) => part.length))).toBeLessThanOrEqual(2 * CONTEXT_LENGTH);
		expect(readAllText(blocks)).toBe(`${LONG_TEXT}new ${LONG_TEXT}`);
	});

	it('collapses unchanged paragraphs that are not next to a change', () => {
		const paragraphs = Array.from({ length: 6 }, (_, index) => `${index} ${LONG_TEXT}`);
		const segments = [
			text('equal', `${paragraphs.join('\n')}\n`),
			text('delete', 'Old'),
			text('equal', `\n${paragraphs.join('\n')}`)
		];

		const blocks = buildTextBlocks(segments);

		expect(blocks.map(({ kind }) => kind)).toEqual([
			'unchanged',
			'paragraph',
			'paragraph',
			'paragraph',
			'unchanged'
		]);
		expect(readAllText(blocks)).toBe([...paragraphs, 'Old', ...paragraphs].join('\n'));
	});

	it('keeps short unchanged paragraphs visible', () => {
		const blocks = buildTextBlocks([text('equal', 'One\nTwo\nThree\n'), text('insert', 'Four')]);

		expect(blocks.every(({ kind }) => kind === 'paragraph')).toBe(true);
	});

	it('marks a paragraph break that was added inside existing text', () => {
		const [first] = buildTextBlocks([
			text('equal', 'One.'),
			text('insert', '\n'),
			text('equal', 'Two.')
		]);

		expect(first).toMatchObject({ paragraph: { breakOperation: 'insert' } });
	});

	it('needs no break mark for a completely new paragraph', () => {
		const [first] = buildTextBlocks([text('insert', 'New.\n'), text('equal', 'Old.')]);

		expect(first).toMatchObject({ paragraph: { breakOperation: null } });
	});

	it('never splits a character when there is no space to cut at', () => {
		const blocks = buildTextBlocks([text('insert', 'a'), text('equal', `x${'🪨'.repeat(400)}`)]);

		for (const part of readParts(blocks[0])) expect(part.isWellFormed()).toBe(true);
	});
});
