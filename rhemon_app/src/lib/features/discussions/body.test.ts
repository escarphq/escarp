// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import {
	MAX_COMMENT_BLOCKS,
	MAX_COMMENT_CHARACTERS,
	MAX_COMMENT_ITEMS,
	MAX_COMMENT_RUNS,
	countCommentCharacters,
	findBodyProblem,
	isWebLink,
	readCommentBody,
	readPlainText,
	writeCommentBody,
	type CommentBlock
} from './body.ts';

function paragraph(text: string): CommentBlock {
	return { type: 'paragraph', content: [{ text, marks: [] }] };
}

describe('readCommentBody', () => {
	it('reads paragraphs, lists and every mark', () => {
		const body = readCommentBody([
			{
				type: 'paragraph',
				content: [
					{ type: 'text', text: 'Plain ' },
					{
						type: 'text',
						text: 'rich',
						marks: [{ type: 'strong' }, { type: 'emphasis' }, { type: 'code' }]
					},
					{ type: 'text', text: 'link', marks: [{ type: 'link', href: 'https://example.org/a' }] }
				]
			},
			{
				type: 'list',
				ordered: true,
				items: [{ content: [{ type: 'text', text: 'one' }] }]
			}
		]);

		expect(body).toEqual({
			unsupported: false,
			blocks: [
				{
					type: 'paragraph',
					content: [
						{ text: 'Plain ', marks: [] },
						{ text: 'rich', marks: [{ type: 'strong' }, { type: 'emphasis' }, { type: 'code' }] },
						{ text: 'link', marks: [{ type: 'link', href: 'https://example.org/a' }] }
					]
				},
				{ type: 'list', ordered: true, items: [{ content: [{ text: 'one', marks: [] }] }] }
			]
		});
	});

	it('accepts an empty body', () => {
		expect(readCommentBody([])).toEqual({ blocks: [], unsupported: false });
	});

	it.each([
		['a body that is not a list', { type: 'paragraph' }],
		['a block without a type', [{ content: [] }]],
		['a paragraph without content', [{ type: 'paragraph' }]],
		['a text run without text', [{ type: 'paragraph', content: [{ type: 'text' }] }]],
		['a list without the ordered flag', [{ type: 'list', items: [] }]],
		['a list item that is not an object', [{ type: 'list', ordered: false, items: ['x'] }]],
		[
			'marks that are not a list',
			[{ type: 'paragraph', content: [{ type: 'text', text: 'a', marks: 'strong' }] }]
		]
	])('rejects %s', (_, value) => {
		expect(readCommentBody(value)).toBeNull();
	});

	it('skips unknown blocks, inlines and marks and reports them', () => {
		const body = readCommentBody([
			{ type: 'quote', content: [] },
			{
				type: 'paragraph',
				content: [
					{ type: 'mention', id: 'x' },
					{ type: 'text', text: 'kept', marks: [{ type: 'underline' }] }
				]
			}
		]);

		expect(body).toEqual({
			unsupported: true,
			blocks: [{ type: 'paragraph', content: [{ text: 'kept', marks: [] }] }]
		});
	});

	it.each(['javascript:alert(1)', 'data:text/html,x', 'mailto:a@example.org', '//example.org', ''])(
		'drops the link mark for %j and keeps the text',
		(href) => {
			const body = readCommentBody([
				{
					type: 'paragraph',
					content: [{ type: 'text', text: 'x', marks: [{ type: 'link', href }] }]
				}
			]);

			expect(body).toEqual({
				unsupported: true,
				blocks: [{ type: 'paragraph', content: [{ text: 'x', marks: [] }] }]
			});
		}
	);
});

describe('isWebLink', () => {
	it.each(['http://example.org', 'https://example.org/path?q=1#x'])('accepts %s', (href) => {
		expect(isWebLink(href)).toBe(true);
	});

	it.each([
		'javascript:alert(1)',
		' https://example.org',
		'https://exa mple.org',
		'https://',
		'ftp://example.org',
		'https://user@example.org',
		'https://user:secret@example.org',
		`https://example.org/${'a'.repeat(1981)}`,
		`https://example.org/${'ä'.repeat(400)}`
	])('rejects %j', (href) => {
		expect(isWebLink(href)).toBe(false);
	});
});

describe('writeCommentBody', () => {
	it('writes typed blocks and omits empty marks', () => {
		const written = writeCommentBody([
			{
				type: 'paragraph',
				content: [
					{ text: 'a', marks: [] },
					{ text: 'b', marks: [{ type: 'link', href: 'https://example.org' }] }
				]
			},
			{ type: 'list', ordered: false, items: [{ content: [{ text: 'c', marks: [] }] }] }
		]);

		expect(written).toEqual([
			{
				type: 'paragraph',
				content: [
					{ type: 'text', text: 'a' },
					{ type: 'text', text: 'b', marks: [{ type: 'link', href: 'https://example.org' }] }
				]
			},
			{ type: 'list', ordered: false, items: [{ content: [{ type: 'text', text: 'c' }] }] }
		]);
	});
});

describe('findBodyProblem', () => {
	it('accepts a comment at every limit', () => {
		expect(findBodyProblem([paragraph('x'.repeat(MAX_COMMENT_CHARACTERS))])).toBeNull();
		expect(findBodyProblem(Array.from({ length: MAX_COMMENT_BLOCKS }, () => paragraph('a')))).toBe(
			null
		);
	});

	it.each([
		['no blocks', []],
		['only whitespace', [paragraph('  \n ')]]
	])('reports a comment with %s as empty', (_, blocks) => {
		expect(findBodyProblem(blocks)).toBe('empty');
	});

	it('counts characters as Unicode code points', () => {
		const blocks = [paragraph('😀'.repeat(MAX_COMMENT_CHARACTERS))];

		expect(countCommentCharacters(blocks)).toBe(MAX_COMMENT_CHARACTERS);
		expect(findBodyProblem(blocks)).toBeNull();
		expect(findBodyProblem([paragraph('😀'.repeat(MAX_COMMENT_CHARACTERS + 1))])).toBe('too_long');
	});

	it('counts the text of list items too', () => {
		const items = [
			{ content: [{ text: 'x'.repeat(MAX_COMMENT_CHARACTERS), marks: [] }] },
			{ content: [{ text: 'y', marks: [] }] }
		];

		expect(findBodyProblem([{ type: 'list', ordered: false, items }])).toBe('too_long');
	});

	it('reports too many blocks, items and runs', () => {
		expect(
			findBodyProblem(Array.from({ length: MAX_COMMENT_BLOCKS + 1 }, () => paragraph('a')))
		).toBe('too_many_blocks');
		const items = Array.from({ length: MAX_COMMENT_ITEMS + 1 }, () => ({
			content: [{ text: 'a', marks: [] }]
		}));
		expect(findBodyProblem([{ type: 'list', ordered: false, items }])).toBe('too_many_items');
		const runs = Array.from({ length: MAX_COMMENT_RUNS + 1 }, () => ({ text: 'a', marks: [] }));
		expect(findBodyProblem([{ type: 'paragraph', content: runs }])).toBe('too_many_runs');
	});
});

describe('readPlainText', () => {
	it('joins runs of a line and separates lines without formatting', () => {
		const content = [
			{ text: 'See ', marks: [] },
			{ text: 'page 12', marks: [{ type: 'strong' as const }] }
		];

		expect(
			readPlainText([
				{ type: 'paragraph', content },
				{ type: 'list', ordered: true, items: [{ content }, { content: [] }] }
			])
		).toBe('See page 12 See page 12 ');
	});
});
