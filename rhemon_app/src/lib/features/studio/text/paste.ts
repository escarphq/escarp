// SPDX-License-Identifier: AGPL-3.0-only

import {
	Fragment,
	Slice,
	type Mark,
	type Node as EditorNode,
	type Schema
} from 'prosemirror-model';
import { withoutUnknownMathFields } from '#lib/features/documents/formulas.ts';
import { collapseControlCharacters } from '#lib/features/documents/plain-text.ts';
import type { MathInline } from '#lib/features/documents/types.ts';
import { isAcceptedLinkHref } from './commands.ts';
import type { IdGenerator } from './convert.ts';

const LINE_BREAKS = /\r\n?|\n/;

const MOVE_ONLY_NODE_TYPES: ReadonlySet<string> = new Set([
	'opaqueInline',
	'opaqueBlock',
	'redaction'
]);

const IDENTIFIED_NODE_TYPES: ReadonlySet<string> = new Set([
	'paragraph',
	'quote',
	'list',
	'listItem'
]);

export type PasteMode = 'clipboard' | 'dragCopy' | 'move';

export interface PasteContext {
	createId: IdGenerator;
	identities: readonly string[];
	mode: PasteMode;
}

function keepPastedMark(mark: Mark, context: PasteContext): boolean {
	if (mark.type.name === 'opaqueMark') return context.mode === 'move';
	return mark.type.name !== 'link' || isAcceptedLinkHref(mark.attrs.href as string);
}

function comesFromSameDocument(node: EditorNode, context: PasteContext): boolean {
	const copied = typeof node.attrs.identity === 'string' ? node.attrs.identity.split(' ') : [];
	return copied.some((identity) => context.identities.includes(identity));
}

function acceptsCitation(node: EditorNode, context: PasteContext): boolean {
	return context.mode !== 'clipboard' || comesFromSameDocument(node, context);
}

function sanitizeCitation(
	node: EditorNode,
	marks: readonly Mark[],
	context: PasteContext
): EditorNode | undefined {
	if (!acceptsCitation(node, context)) return undefined;
	const data = node.attrs.data as { id: string };
	const kept = context.mode === 'move' ? data : { ...data, id: context.createId() };
	return node.type.create({ ...node.attrs, data: kept, identity: null }, null, marks);
}

function sanitizeNode(node: EditorNode, context: PasteContext): EditorNode | undefined {
	const typeName = node.type.name;
	if (MOVE_ONLY_NODE_TYPES.has(typeName) && context.mode !== 'move') return undefined;
	const marks = node.marks.filter((mark) => keepPastedMark(mark, context));
	if (node.isText) {
		return node.type.schema.text(collapseControlCharacters(node.text ?? ''), marks);
	}
	if (typeName === 'citation') return sanitizeCitation(node, marks, context);
	if (typeName === 'math' && context.mode !== 'move') {
		const data = withoutUnknownMathFields(node.attrs.data as MathInline);
		return node.type.create({ data }, null, marks);
	}
	const mintsId = IDENTIFIED_NODE_TYPES.has(typeName) && context.mode !== 'move';
	const attrs = mintsId ? { ...node.attrs, id: context.createId() } : node.attrs;
	return node.type.create(attrs, sanitizeFragment(node.content, context), marks);
}

function sanitizeFragment(fragment: Fragment, context: PasteContext): Fragment {
	const nodes: EditorNode[] = [];
	fragment.forEach((node) => {
		const sanitized = sanitizeNode(node, context);
		if (sanitized) nodes.push(sanitized);
	});
	return Fragment.fromArray(nodes);
}

export function sanitizePastedSlice(slice: Slice, context: PasteContext): Slice {
	return new Slice(sanitizeFragment(slice.content, context), slice.openStart, slice.openEnd);
}

export function parseSingleLineText(schema: Schema, text: string): Slice {
	const line = collapseControlCharacters(text.split(LINE_BREAKS).join(' '));
	return line === '' ? Slice.empty : new Slice(Fragment.from(schema.text(line)), 0, 0);
}
