// SPDX-License-Identifier: AGPL-3.0-only

import { Fragment, Slice } from 'prosemirror-model';
import { describe, expect, it } from 'vitest';
import type { CommentBlock } from './body.ts';
import {
	commentSchema,
	createCommentDocument,
	readCommentDocument,
	sanitizePastedComment
} from './comment-document.ts';

describe('comment document conversion', () => {
	const blocks: CommentBlock[] = [
		{
			type: 'paragraph',
			content: [
				{ text: 'Plain ', marks: [] },
				{ text: 'strong', marks: [{ type: 'strong' }] },
				{
					text: 'both',
					marks: [
						{ type: 'strong' },
						{ type: 'emphasis' },
						{ type: 'link', href: 'https://example.org' }
					]
				}
			]
		},
		{ type: 'list', ordered: true, items: [{ content: [{ text: 'first', marks: [] }] }] },
		{
			type: 'list',
			ordered: false,
			items: [{ content: [{ text: 'bullet', marks: [{ type: 'code' }] }] }]
		}
	];

	it('reads back exactly what it created', () => {
		expect(readCommentDocument(createCommentDocument(blocks))).toEqual(blocks);
	});

	it('keeps the canonical mark order regardless of the order it was given in', () => {
		const shuffled: CommentBlock[] = [
			{
				type: 'paragraph',
				content: [
					{
						text: 'x',
						marks: [
							{ type: 'link', href: 'https://example.org' },
							{ type: 'emphasis' },
							{ type: 'strong' }
						]
					}
				]
			}
		];

		expect(readCommentDocument(createCommentDocument(shuffled))).toEqual([
			{
				type: 'paragraph',
				content: [
					{
						text: 'x',
						marks: [
							{ type: 'strong' },
							{ type: 'emphasis' },
							{ type: 'link', href: 'https://example.org' }
						]
					}
				]
			}
		]);
	});

	it('creates an editable empty document and reads it as no blocks', () => {
		const doc = createCommentDocument([]);

		expect(doc.childCount).toBe(1);
		expect(readCommentDocument(doc)).toEqual([]);
	});

	it('drops empty paragraphs, blank list items and lists without text', () => {
		const doc = commentSchema.nodes.doc.create(null, [
			commentSchema.nodes.paragraph.create(),
			commentSchema.nodes.paragraph.create(null, commentSchema.text('  ')),
			commentSchema.nodes.list.create(null, [commentSchema.nodes.listItem.create()]),
			commentSchema.nodes.paragraph.create(null, commentSchema.text('kept'))
		]);

		expect(readCommentDocument(doc)).toEqual([
			{ type: 'paragraph', content: [{ text: 'kept', marks: [] }] }
		]);
	});
});

describe('sanitizePastedComment', () => {
	it('replaces control characters in pasted text', () => {
		const paragraph = commentSchema.nodes.paragraph.create(null, commentSchema.text('a\tb\u0007c'));

		const slice = sanitizePastedComment(new Slice(Fragment.from(paragraph), 0, 0));

		expect(slice.content.textBetween(0, slice.content.size)).toBe('a b c');
	});

	it('keeps the marks of pasted text', () => {
		const strong = commentSchema.marks.strong.create();
		const paragraph = commentSchema.nodes.paragraph.create(
			null,
			commentSchema.text('bold', [strong])
		);

		const slice = sanitizePastedComment(new Slice(Fragment.from(paragraph), 0, 0));

		expect(slice.content.firstChild?.firstChild?.marks[0].type.name).toBe('strong');
	});
});
