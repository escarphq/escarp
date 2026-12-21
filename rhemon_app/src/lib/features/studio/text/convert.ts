// SPDX-License-Identifier: AGPL-3.0-only

import type { Mark as EditorMark, Node as EditorNode, Schema } from 'prosemirror-model';
import { isMathInline } from '#lib/features/documents/formulas.ts';
import type { Inline, Mark, TextBlock } from '#lib/features/documents/types.ts';
import { collapseControlCharacters } from '#lib/features/documents/plain-text.ts';
import { isAcceptedLinkHref } from './commands.ts';
import { SIMPLE_MARKS, type SimpleMarkName } from './schema.ts';

export type CitationLabeler = (citation: Record<string, unknown>) => string;

export type IdGenerator = () => string;

type Fields = Record<string, unknown>;

const SIMPLE_MARK_NAMES: ReadonlySet<string> = new Set(SIMPLE_MARKS);

function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function listRecords(value: unknown): Record<string, unknown>[] {
	return Array.isArray(value) ? value.filter(isRecord) : [];
}

function splitFields(record: Record<string, unknown>, known: readonly string[]): Fields | null {
	const fields: Fields = {};
	for (const [key, value] of Object.entries(record)) {
		if (!known.includes(key)) fields[key] = value;
	}
	return Object.keys(fields).length > 0 ? fields : null;
}

function withFields<Value extends object>(value: Value, fields: unknown): Value {
	return isRecord(fields) ? { ...value, ...fields } : value;
}

function toEditorMarks(schema: Schema, marks: unknown): EditorMark[] {
	return listRecords(marks).map((mark) => {
		if (typeof mark.type === 'string' && SIMPLE_MARK_NAMES.has(mark.type)) {
			return schema.marks[mark.type].create({ fields: splitFields(mark, ['type']) });
		}
		if (mark.type === 'link' && typeof mark.href === 'string') {
			return schema.marks.link.create({
				href: mark.href,
				fields: splitFields(mark, ['type', 'href'])
			});
		}
		return schema.marks.opaqueMark.create({ data: mark });
	});
}

function toEditorInlines(
	schema: Schema,
	content: unknown,
	labelCitation: CitationLabeler
): EditorNode[] {
	const nodes: EditorNode[] = [];
	for (const inline of listRecords(content)) {
		if (inline.type === 'text' && typeof inline.text === 'string' && inline.text !== '') {
			const marks = toEditorMarks(schema, inline.marks);
			const fields = splitFields(inline, ['type', 'text', 'marks']);
			if (fields) marks.push(schema.marks.runFields.create({ fields }));
			nodes.push(schema.text(inline.text, marks));
		} else if (inline.type === 'citation') {
			nodes.push(schema.nodes.citation.create({ data: inline, label: labelCitation(inline) }));
		} else if (isMathInline(inline)) {
			nodes.push(schema.nodes.math.create({ data: inline }));
		} else if (inline.type === 'redaction') {
			nodes.push(schema.nodes.redaction.create());
		} else {
			nodes.push(schema.nodes.opaqueInline.create({ data: inline }));
		}
	}
	return nodes;
}

function toEditorBlock(
	schema: Schema,
	block: Record<string, unknown>,
	labelCitation: CitationLabeler
): EditorNode {
	if (block.type === 'paragraph') {
		return schema.nodes.paragraph.create(
			{ id: block.id ?? null, fields: splitFields(block, ['id', 'type', 'content']) },
			toEditorInlines(schema, block.content, labelCitation)
		);
	}
	if (block.type === 'quote') {
		return schema.nodes.quote.create(
			{
				id: block.id ?? null,
				fields: splitFields(block, ['id', 'type', 'content', 'attribution'])
			},
			[
				schema.nodes.quoteText.create(null, toEditorInlines(schema, block.content, labelCitation)),
				schema.nodes.quoteAttribution.create(
					null,
					toEditorInlines(schema, block.attribution, labelCitation)
				)
			]
		);
	}
	if (block.type === 'list' && listRecords(block.items).length > 0) {
		const items = listRecords(block.items).map((item) =>
			schema.nodes.listItem.create(
				{ id: item.id ?? null, fields: splitFields(item, ['id', 'content']) },
				toEditorInlines(schema, item.content, labelCitation)
			)
		);
		return schema.nodes.list.create(
			{
				id: block.id ?? null,
				ordered: block.ordered === true,
				fields: splitFields(block, ['id', 'type', 'ordered', 'items'])
			},
			items
		);
	}
	return schema.nodes.opaqueBlock.create({ data: block });
}

export function createHeadingDocument(
	schema: Schema,
	content: unknown,
	labelCitation: CitationLabeler
): EditorNode {
	return schema.nodes.doc.create(null, toEditorInlines(schema, content, labelCitation));
}

export function createTextDocument(
	schema: Schema,
	blocks: unknown,
	labelCitation: CitationLabeler
): EditorNode {
	const children = listRecords(blocks).map((block) => toEditorBlock(schema, block, labelCitation));
	if (children.length === 0) children.push(schema.nodes.paragraph.create());
	return schema.nodes.doc.create(null, children);
}

function fromEditorMarks(marks: readonly EditorMark[]): { marks: Mark[]; fields: unknown } {
	const result: Mark[] = [];
	let fields: unknown = null;
	for (const mark of marks) {
		const name = mark.type.name;
		if (name === 'runFields') fields = mark.attrs.fields;
		else if (name === 'opaqueMark') result.push(mark.attrs.data as Mark);
		else if (name === 'link') {
			const href = mark.attrs.href as string;
			if (isAcceptedLinkHref(href)) {
				result.push(withFields({ type: 'link', href }, mark.attrs.fields));
			}
		} else {
			result.push(withFields({ type: name as SimpleMarkName }, mark.attrs.fields));
		}
	}
	return { marks: result, fields };
}

function readInline(child: EditorNode, ids: IdRegistry): Inline {
	if (child.isText) {
		const { marks, fields } = fromEditorMarks(child.marks);
		const text = collapseControlCharacters(child.text ?? '');
		return withFields({ type: 'text', text, ...(marks.length > 0 ? { marks } : {}) }, fields);
	}
	if (child.type.name === 'redaction') return { type: 'redaction' };
	const data = child.attrs.data as Inline;
	if (child.type.name !== 'citation') return data;
	const id = ids.claim(data.id);
	return id === data.id ? data : { ...data, id };
}

export function readInlines(parent: EditorNode, ids: IdRegistry): Inline[] {
	const inlines: Inline[] = [];
	parent.forEach((child) => inlines.push(readInline(child, ids)));
	return inlines;
}

export class IdRegistry {
	readonly #seen = new Set<string>();
	readonly #createId: IdGenerator;

	constructor(createId: IdGenerator) {
		this.#createId = createId;
	}

	claim(id: unknown): string {
		const claimed = typeof id === 'string' && !this.#seen.has(id) ? id : this.#createId();
		this.#seen.add(claimed);
		return claimed;
	}

	claimAll(ids: readonly unknown[]): boolean {
		if (ids.some((id) => typeof id !== 'string' || this.#seen.has(id))) return false;
		for (const id of ids) this.#seen.add(id as string);
		return true;
	}
}

function listCitationIds(parent: EditorNode): unknown[] {
	const ids: unknown[] = [];
	parent.forEach((child) => {
		if (child.type.name === 'citation') ids.push((child.attrs.data as Inline).id);
	});
	return ids;
}

function listBlockIds(block: EditorNode): unknown[] {
	if (block.type.name === 'opaqueBlock') return [];
	if (block.type.name === 'paragraph') return [block.attrs.id, ...listCitationIds(block)];
	if (block.type.name === 'quote') {
		return [block.attrs.id, ...block.children.flatMap(listCitationIds)];
	}
	const ids: unknown[] = [block.attrs.id];
	block.forEach((item) => ids.push(item.attrs.id, ...listCitationIds(item)));
	return ids;
}

function readBlock(block: EditorNode, ids: IdRegistry): TextBlock {
	if (block.type.name === 'opaqueBlock') return block.attrs.data as TextBlock;
	const id = ids.claim(block.attrs.id);
	if (block.type.name === 'paragraph') {
		return withFields(
			{ id, type: 'paragraph', content: readInlines(block, ids) },
			block.attrs.fields
		);
	}
	if (block.type.name === 'quote') {
		const [content, attribution] = block.children.map((part) => readInlines(part, ids));
		return withFields(
			{ id, type: 'quote', content, ...(attribution.length > 0 ? { attribution } : {}) },
			block.attrs.fields
		);
	}
	const items: Record<string, unknown>[] = [];
	block.forEach((item) => {
		items.push(
			withFields(
				{ id: ids.claim(item.attrs.id), content: readInlines(item, ids) },
				item.attrs.fields
			)
		);
	});
	return withFields(
		{ id, type: 'list', ordered: block.attrs.ordered === true, items },
		block.attrs.fields
	);
}

function fingerprintBlock(block: EditorNode): string {
	return `${block.type.name}\u0000${String(block.attrs.id)}\u0000${block.textContent}`;
}

function indexBlocksByFingerprint(original: EditorNode): Map<string, number[]> {
	const indexes = new Map<string, number[]>();
	original.forEach((block, _offset, index) => {
		const fingerprint = fingerprintBlock(block);
		const bucket = indexes.get(fingerprint);
		if (bucket) bucket.push(index);
		else indexes.set(fingerprint, [index]);
	});
	return indexes;
}

function findEqualBlockIndex(
	indexes: ReadonlyMap<string, readonly number[]>,
	original: EditorNode,
	block: EditorNode
): number {
	const candidates = indexes.get(fingerprintBlock(block)) ?? [];
	return candidates.find((index) => original.child(index).eq(block)) ?? -1;
}

export function readTextBlocks(
	document: EditorNode,
	original: EditorNode,
	originalBlocks: readonly TextBlock[],
	createId: IdGenerator
): TextBlock[] {
	const ids = new IdRegistry(createId);
	const blocks: TextBlock[] = [];
	const originalIndexes = indexBlocksByFingerprint(original);
	document.forEach((block) => {
		const index = findEqualBlockIndex(originalIndexes, original, block);
		if (index !== -1 && index < originalBlocks.length && ids.claimAll(listBlockIds(block))) {
			blocks.push(originalBlocks[index]);
			return;
		}
		blocks.push(readBlock(block, ids));
	});
	return blocks;
}
