// SPDX-License-Identifier: AGPL-3.0-only

import {
	Fragment,
	Schema,
	Slice,
	type Mark,
	type MarkSpec,
	type Node,
	type ParseRule
} from 'prosemirror-model';
import { collapseControlCharacters } from '#lib/features/documents/plain-text.ts';
import {
	isWebLink,
	type CommentBlock,
	type CommentListItem,
	type CommentMark,
	type CommentRun
} from './body.ts';

export const COMMENT_MARKS = ['strong', 'emphasis', 'code'] as const;

export type CommentMarkName = (typeof COMMENT_MARKS)[number];

const LINK_RELATIONS = 'nofollow ugc noopener';

const MARK_ORDER = ['strong', 'emphasis', 'code', 'link'];

function plainMark(parseDOM: ParseRule[], tag: string): MarkSpec {
	return { parseDOM, toDOM: () => [tag, 0] };
}

export const commentSchema = new Schema({
	nodes: {
		doc: { content: 'block+' },
		paragraph: {
			group: 'block',
			content: 'inline*',
			parseDOM: [{ tag: 'p' }],
			toDOM: () => ['p', 0]
		},
		list: {
			group: 'block',
			content: 'listItem+',
			attrs: { ordered: { default: false } },
			parseDOM: [
				{ tag: 'ul', getAttrs: () => ({ ordered: false }) },
				{ tag: 'ol', getAttrs: () => ({ ordered: true }) }
			],
			toDOM: (node) => [node.attrs.ordered ? 'ol' : 'ul', 0]
		},
		listItem: {
			content: 'inline*',
			defining: true,
			parseDOM: [{ tag: 'li' }],
			toDOM: () => ['li', 0]
		},
		text: { group: 'inline' }
	},
	marks: {
		strong: plainMark(
			[
				{ tag: 'strong' },
				{ tag: 'b', getAttrs: (node: HTMLElement) => node.style.fontWeight !== 'normal' && null }
			],
			'strong'
		),
		emphasis: plainMark([{ tag: 'em' }, { tag: 'i' }], 'em'),
		code: plainMark([{ tag: 'code' }], 'code'),
		link: {
			attrs: { href: {} },
			inclusive: false,
			parseDOM: [
				{
					tag: 'a[href]',
					getAttrs: (node: HTMLElement) => {
						const href = node.getAttribute('href') ?? '';
						return isWebLink(href) ? { href } : false;
					}
				}
			],
			toDOM: (mark) => ['a', { href: mark.attrs.href as string, rel: LINK_RELATIONS }, 0]
		}
	}
});

function createMark(mark: CommentMark): Mark {
	return mark.type === 'link'
		? commentSchema.marks.link.create({ href: mark.href })
		: commentSchema.marks[mark.type].create();
}

function createInline(runs: readonly CommentRun[]): Node[] {
	return runs
		.filter((run) => run.text !== '')
		.map((run) => commentSchema.text(run.text, run.marks.map(createMark)));
}

function createBlock(block: CommentBlock): Node {
	if (block.type === 'paragraph') {
		return commentSchema.nodes.paragraph.create(null, createInline(block.content));
	}
	const items = block.items.map((item) =>
		commentSchema.nodes.listItem.create(null, createInline(item.content))
	);
	return commentSchema.nodes.list.create({ ordered: block.ordered }, items);
}

export function createCommentDocument(blocks: readonly CommentBlock[]): Node {
	const nodes = blocks.filter((block) => block.type === 'paragraph' || block.items.length > 0);
	if (nodes.length === 0) return commentSchema.topNodeType.createAndFill() as Node;
	return commentSchema.topNodeType.create(null, nodes.map(createBlock));
}

function sortMarks(marks: readonly Mark[]): CommentMark[] {
	return [...marks]
		.sort((a, b) => MARK_ORDER.indexOf(a.type.name) - MARK_ORDER.indexOf(b.type.name))
		.map((mark) =>
			mark.type.name === 'link'
				? { type: 'link', href: mark.attrs.href as string }
				: ({ type: mark.type.name } as CommentMark)
		);
}

function readRuns(node: Node): CommentRun[] {
	const runs: CommentRun[] = [];
	node.forEach((child) => {
		if (child.isText && child.text) {
			runs.push({ text: child.text.replaceAll('\u00a0', ' '), marks: sortMarks(child.marks) });
		}
	});
	return runs;
}

function hasText(runs: readonly CommentRun[]): boolean {
	return runs.some((run) => run.text.trim() !== '');
}

export function readCommentDocument(doc: Node): CommentBlock[] {
	const blocks: CommentBlock[] = [];
	doc.forEach((node) => {
		if (node.type.name === 'paragraph') {
			const content = readRuns(node);
			if (hasText(content)) blocks.push({ type: 'paragraph', content });
			return;
		}
		const items: CommentListItem[] = [];
		node.forEach((item) => {
			const content = readRuns(item);
			if (hasText(content)) items.push({ content });
		});
		if (items.length > 0) {
			blocks.push({ type: 'list', ordered: node.attrs.ordered === true, items });
		}
	});
	return blocks;
}

function sanitizeFragment(fragment: Fragment): Fragment {
	const nodes: Node[] = [];
	fragment.forEach((node) => {
		if (node.isText) {
			const text = collapseControlCharacters(node.text ?? '');
			if (text !== '') nodes.push(commentSchema.text(text, node.marks));
		} else {
			nodes.push(node.copy(sanitizeFragment(node.content)));
		}
	});
	return Fragment.fromArray(nodes);
}

export function sanitizePastedComment(slice: Slice): Slice {
	return new Slice(sanitizeFragment(slice.content), slice.openStart, slice.openEnd);
}
