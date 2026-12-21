// SPDX-License-Identifier: AGPL-3.0-only

import type { MarkType, Node as EditorNode } from 'prosemirror-model';
import { TextSelection, type Command, type EditorState, type Transaction } from 'prosemirror-state';

export type ListKind = 'bulleted' | 'numbered';

const LISTABLE_BLOCKS: ReadonlySet<string> = new Set(['paragraph', 'list']);
const LINK_PROTOCOLS: ReadonlySet<string> = new Set(['http:', 'https:', 'mailto:']);
const MAX_HREF_LENGTH = 2048;

const FORBIDDEN_HREF_CHARACTERS = /[\p{Cc}\p{White_Space}]/u;

export function isAcceptedLinkHref(href: string): boolean {
	if (href.length > MAX_HREF_LENGTH * 2 || [...href].length > MAX_HREF_LENGTH) return false;
	if (FORBIDDEN_HREF_CHARACTERS.test(href)) return false;
	try {
		const url = new URL(href);
		if (!LINK_PROTOCOLS.has(url.protocol)) return false;
		return url.protocol === 'mailto:' ? url.pathname !== '' : url.hostname !== '';
	} catch {
		return false;
	}
}

export function normalizeLinkHref(input: string): string | undefined {
	const href = input.trim();
	return isAcceptedLinkHref(href) ? href : undefined;
}

export function isMarkActive(state: EditorState, type: MarkType): boolean {
	const { from, $from, to, empty } = state.selection;
	if (empty) return type.isInSet(state.storedMarks ?? $from.marks()) !== undefined;
	return state.doc.rangeHasMark(from, to, type);
}

export function findLinkHref(state: EditorState): string | undefined {
	const type = state.schema.marks.link;
	const { $from, from, to, empty } = state.selection;
	if (empty) return type.isInSet($from.marks())?.attrs.href as string | undefined;
	let href: string | undefined;
	state.doc.nodesBetween(from, to, (node) => {
		href ??= type.isInSet(node.marks)?.attrs.href as string | undefined;
	});
	return href;
}

function findMarkRange(state: EditorState, type: MarkType): { from: number; to: number } {
	const { $from, from, to, empty } = state.selection;
	const mark = empty ? type.isInSet($from.marks()) : undefined;
	if (!mark) return { from, to };
	const parent = $from.parent;
	let runStart: number | undefined;
	let position = $from.start();
	for (let index = 0; index < parent.childCount; index += 1) {
		const next = position + parent.child(index).nodeSize;
		if (!mark.isInSet(parent.child(index).marks)) {
			runStart = undefined;
		} else {
			runStart ??= position;
			if (next >= $from.pos) {
				let runEnd = next;
				for (let later = index + 1; later < parent.childCount; later += 1) {
					if (!mark.isInSet(parent.child(later).marks)) break;
					runEnd += parent.child(later).nodeSize;
				}
				return { from: runStart, to: runEnd };
			}
		}
		position = next;
	}
	return { from, to };
}

export function setLink(href: string | undefined): Command {
	return (state, dispatch) => {
		const type = state.schema.marks.link;
		const range = findMarkRange(state, type);
		if (range.from === range.to) return false;
		if (dispatch) {
			const transaction = state.tr.removeMark(range.from, range.to, type);
			if (href !== undefined) transaction.addMark(range.from, range.to, type.create({ href }));
			dispatch(transaction.scrollIntoView());
		}
		return true;
	};
}

function readListKind(node: EditorNode): ListKind {
	return node.attrs.ordered === true ? 'numbered' : 'bulleted';
}

export function findListKind(state: EditorState): ListKind | undefined {
	const { $from, $to } = state.selection;
	if ($from.depth < 1) return undefined;
	const kinds = new Set<ListKind | undefined>();
	state.doc.forEach((block, _offset, index) => {
		if (index < $from.index(0) || index > $to.index(0)) return;
		kinds.add(block.type.name === 'list' ? readListKind(block) : undefined);
	});
	return kinds.size === 1 ? [...kinds][0] : undefined;
}

function coveredBlocks(state: EditorState) {
	const { $from, $to } = state.selection;
	const first = $from.index(0);
	const last = $to.index(0);
	const blocks: EditorNode[] = [];
	for (let index = first; index <= last; index += 1) blocks.push(state.doc.child(index));
	return { blocks, start: $from.before(1), end: $to.after(1) };
}

export function toggleList(kind: ListKind): Command {
	return (state, dispatch) => {
		const { schema, selection } = state;
		if (selection.$from.depth < 1 || state.doc.type !== schema.topNodeType) return false;
		const { blocks, start, end } = coveredBlocks(state);
		if (blocks.some((block) => !LISTABLE_BLOCKS.has(block.type.name))) return false;
		const ordered = kind === 'numbered';
		const unwrap = blocks.every(
			(block) => block.type.name === 'list' && block.attrs.ordered === ordered
		);
		let replacement: EditorNode[];
		let shift: number | undefined;
		if (unwrap) {
			replacement = [];
			for (const list of blocks) {
				list.forEach((item) =>
					replacement.push(
						schema.nodes.paragraph.create(
							{ id: item.attrs.id as unknown, fields: null },
							item.content
						)
					)
				);
			}
			shift = -1;
		} else {
			const items: EditorNode[] = [];
			for (const block of blocks) {
				if (block.type.name === 'list') block.forEach((item) => items.push(item));
				else
					items.push(
						schema.nodes.listItem.create({ id: block.attrs.id as unknown }, block.content)
					);
			}
			const [first] = blocks;
			const listAttrs =
				first.type.name === 'list' ? { ...first.attrs, ordered } : { id: null, ordered };
			replacement = [schema.nodes.list.create(listAttrs, items)];
			shift = blocks.every((block) => block.type.name === 'paragraph') ? 1 : undefined;
		}
		if (!dispatch) return true;
		const transaction = state.tr.replaceWith(start, end, replacement);
		const anchor = shift === undefined ? start : selection.from + shift;
		const head = shift === undefined ? start : selection.to + shift;
		const size = transaction.doc.content.size;
		const clamp = (position: number) => Math.min(Math.max(position, 0), size);
		const $anchor = transaction.doc.resolve(clamp(anchor));
		const $head = transaction.doc.resolve(clamp(head));
		transaction.setSelection(
			$anchor.parent.isTextblock && $head.parent.isTextblock
				? TextSelection.between($anchor, $head)
				: TextSelection.near($anchor)
		);
		dispatch(transaction.scrollIntoView());
		return true;
	};
}

export function isQuoteSelected(state: EditorState): boolean {
	if (state.selection.$from.depth < 1) return false;
	return coveredBlocks(state).blocks.every((block) => block.type.name === 'quote');
}

function unwrapQuote(quote: EditorNode): EditorNode[] {
	const { paragraph } = quote.type.schema.nodes;
	const [content, attribution] = quote.children;
	const paragraphs = [paragraph.create({ id: quote.attrs.id as unknown }, content.content)];
	if (attribution.childCount > 0) paragraphs.push(paragraph.create(null, attribution.content));
	return paragraphs;
}

function wrapInQuote(paragraph: EditorNode): EditorNode {
	const { quote, quoteText, quoteAttribution } = paragraph.type.schema.nodes;
	return quote.create({ id: paragraph.attrs.id as unknown }, [
		quoteText.create(null, paragraph.content),
		quoteAttribution.create()
	]);
}

export const toggleQuote: Command = (state, dispatch) => {
	if (state.selection.$from.depth < 1 || state.doc.type !== state.schema.topNodeType) return false;
	const { blocks, start, end } = coveredBlocks(state);
	const unwrap = isQuoteSelected(state);
	if (!unwrap && blocks.some((block) => block.type.name !== 'paragraph')) return false;
	if (!dispatch) return true;
	const replacement = unwrap ? blocks.flatMap(unwrapQuote) : blocks.map(wrapInQuote);
	const transaction = state.tr.replaceWith(start, end, replacement);
	const position = state.selection.from + (unwrap ? -1 : 1);
	const $position = transaction.doc.resolve(
		Math.min(Math.max(position, 0), transaction.doc.content.size)
	);
	transaction.setSelection(TextSelection.near($position));
	dispatch(transaction.scrollIntoView());
	return true;
};

export const continueAfterQuotePart: Command = (state, dispatch) => {
	const { $to } = state.selection;
	const part = $to.parent.type.name;
	if (part !== 'quoteText' && part !== 'quoteAttribution') return false;
	if (!dispatch) return true;
	const transaction = state.tr;
	if (part === 'quoteText') {
		transaction.setSelection(TextSelection.create(transaction.doc, $to.after() + 1));
	} else {
		const after = $to.after(1);
		transaction.insert(after, state.schema.nodes.paragraph.create());
		transaction.setSelection(TextSelection.create(transaction.doc, after + 1));
	}
	dispatch(transaction.scrollIntoView());
	return true;
};

export const leaveQuotePartAtStart: Command = (state, dispatch) => {
	const { $from, empty } = state.selection;
	if (!empty || $from.parentOffset !== 0) return false;
	if ($from.parent.type.name === 'quoteText') return toggleQuote(state, dispatch);
	if ($from.parent.type.name !== 'quoteAttribution') return false;
	if (dispatch) {
		const selection = TextSelection.create(state.doc, $from.before() - 1);
		dispatch(state.tr.setSelection(selection).scrollIntoView());
	}
	return true;
};

function liftListItem(
	state: EditorState,
	dispatch: ((transaction: Transaction) => void) | undefined
): boolean {
	const { $from, empty } = state.selection;
	if (!empty || $from.depth !== 2 || $from.parent.type.name !== 'listItem') return false;
	if (!dispatch) return true;
	const { schema } = state;
	const list = $from.node(1);
	const index = $from.index(1);
	const item = list.child(index);
	const before: EditorNode[] = [];
	const after: EditorNode[] = [];
	list.forEach((child, _offset, childIndex) => {
		if (childIndex < index) before.push(child);
		if (childIndex > index) after.push(child);
	});
	const replacement: EditorNode[] = [];
	if (before.length > 0) replacement.push(list.type.create(list.attrs, before));
	const paragraph = schema.nodes.paragraph.create({ id: item.attrs.id as unknown }, item.content);
	replacement.push(paragraph);
	if (after.length > 0) {
		replacement.push(list.type.create({ ...list.attrs, id: null, fields: null }, after));
	}
	const start = $from.before(1);
	const transaction = state.tr.replaceWith(start, $from.after(1), replacement);
	const paragraphStart =
		start + (before.length > 0 ? replacement[0].nodeSize : 0) + 1 + $from.parentOffset;
	transaction.setSelection(TextSelection.create(transaction.doc, paragraphStart));
	dispatch(transaction.scrollIntoView());
	return true;
}

export const exitEmptyListItem: Command = (state, dispatch) => {
	if (state.selection.$from.parent.content.size > 0) return false;
	return liftListItem(state, dispatch);
};

export const liftListItemAtStart: Command = (state, dispatch) => {
	if (state.selection.$from.parentOffset !== 0) return false;
	return liftListItem(state, dispatch);
};
