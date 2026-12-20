// SPDX-License-Identifier: AGPL-3.0-only

import {
	Fragment,
	Slice,
	type Mark,
	type Node as EditorNode,
	type Schema
} from 'prosemirror-model';
import { collapseControlCharacters } from '#lib/features/documents/plain-text.ts';
import { isAcceptedLinkHref } from './commands.ts';
import type { IdGenerator } from './convert.ts';

const LINE_BREAKS = /\r\n?|\n/;

const UNKNOWN_NODE_TYPES: ReadonlySet<string> = new Set(['opaqueInline', 'opaqueBlock']);

export type UnknownContentKeys = ReadonlySet<string>;

interface PasteContext {
	createId: IdGenerator;
	existingUnknown: UnknownContentKeys;
	keepsCitationIds: boolean;
}

function unknownContentKey(data: unknown): string {
	return JSON.stringify(data);
}

export function listUnknownContent(document: EditorNode): UnknownContentKeys {
	const keys = new Set<string>();
	document.descendants((node) => {
		if (UNKNOWN_NODE_TYPES.has(node.type.name)) keys.add(unknownContentKey(node.attrs.data));
		for (const mark of node.marks) {
			if (mark.type.name === 'opaqueMark') keys.add(unknownContentKey(mark.attrs.data));
		}
	});
	return keys;
}

function keepPastedMark(mark: Mark, context: PasteContext): boolean {
	if (mark.type.name === 'opaqueMark') {
		return context.existingUnknown.has(unknownContentKey(mark.attrs.data));
	}
	return mark.type.name !== 'link' || isAcceptedLinkHref(mark.attrs.href as string);
}

function keepPastedNode(node: EditorNode, context: PasteContext): boolean {
	return (
		!UNKNOWN_NODE_TYPES.has(node.type.name) ||
		context.existingUnknown.has(unknownContentKey(node.attrs.data))
	);
}

function sanitizeNode(node: EditorNode, context: PasteContext): EditorNode | undefined {
	if (!keepPastedNode(node, context)) return undefined;
	const marks = node.marks.filter((mark) => keepPastedMark(mark, context));
	if (node.isText) {
		return node.type.schema.text(collapseControlCharacters(node.text ?? ''), marks);
	}
	if (node.type.name === 'citation' && !context.keepsCitationIds) {
		return node.type.create(
			{ ...node.attrs, data: { ...(node.attrs.data as object), id: context.createId() } },
			null,
			marks
		);
	}
	return node.type.create(node.attrs, sanitizeFragment(node.content, context), marks);
}

function sanitizeFragment(fragment: Fragment, context: PasteContext): Fragment {
	const nodes: EditorNode[] = [];
	fragment.forEach((node) => {
		const sanitized = sanitizeNode(node, context);
		if (sanitized) nodes.push(sanitized);
	});
	return Fragment.fromArray(nodes);
}

export function sanitizePastedSlice(
	slice: Slice,
	createId: IdGenerator,
	existingUnknown: UnknownContentKeys,
	keepsCitationIds: boolean
): Slice {
	const context = { createId, existingUnknown, keepsCitationIds };
	return new Slice(sanitizeFragment(slice.content, context), slice.openStart, slice.openEnd);
}

export function parseSingleLineText(schema: Schema, text: string): Slice {
	const line = collapseControlCharacters(text.split(LINE_BREAKS).join(' '));
	return line === '' ? Slice.empty : new Slice(Fragment.from(schema.text(line)), 0, 0);
}
