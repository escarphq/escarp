// SPDX-License-Identifier: AGPL-3.0-only

import { numberCitedSources } from '#lib/features/documents/citations.ts';
import {
	buildDocumentTree,
	listReadingOrder,
	type DocumentTree
} from '#lib/features/documents/tree.ts';
import type {
	ArticleDocument,
	DocumentNode,
	NodeId,
	SourceId
} from '#lib/features/documents/types.ts';
import { formatCitation } from '#lib/features/reader/citation-style.ts';
import { m } from '#lib/paraglide/messages.js';

export type ElementKind =
	| 'title'
	| 'heading'
	| 'section'
	| 'group'
	| 'text'
	| 'paragraph'
	| 'list'
	| 'list-item'
	| 'figure'
	| 'facts'
	| 'fact'
	| 'shape'
	| 'path'
	| 'citation'
	| 'source'
	| 'removed'
	| 'unknown';

export interface OutlineItem {
	id: string;
	aliases: readonly string[];
	kind: ElementKind;
	text: string;
	selectable: boolean;
	items: readonly OutlineItem[];
	mediaId?: string;
}

export interface DocumentOutline {
	content: readonly OutlineItem[];
	sources: readonly OutlineItem[];
}

type ElementRecord = Record<string, unknown>;

interface OutlineContext {
	document: ArticleDocument;
	tree: DocumentTree;
	numbers: ReadonlyMap<SourceId, number>;
}

const MAX_STRING_DEPTH = 32;
const TEXT_SEPARATOR = ' · ';

function isRecord(value: unknown): value is ElementRecord {
	return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function listRecords(value: unknown): ElementRecord[] {
	return Array.isArray(value) ? value.filter(isRecord) : [];
}

function readId(value: unknown): string {
	return typeof value === 'string' ? value : '';
}

function joinTexts(texts: readonly string[]): string {
	return texts.filter((text) => text !== '').join(TEXT_SEPARATOR);
}

function collectStrings(value: unknown, depth = 0): string[] {
	if (typeof value === 'string') return value.trim() === '' ? [] : [value];
	if (typeof value !== 'object' || value === null || depth > MAX_STRING_DEPTH) return [];
	return Object.entries(value)
		.filter(([key]) => Array.isArray(value) || !['id', 'type', 'children', 'frames'].includes(key))
		.flatMap(([, entry]) => collectStrings(entry, depth + 1));
}

function createItem(
	id: string,
	kind: ElementKind,
	text: string,
	items: readonly OutlineItem[] = [],
	selectable = true
): OutlineItem {
	return { id, aliases: [], kind, text, items, selectable: selectable && id !== '' };
}

function describeSource(document: ArticleDocument, sourceId: SourceId): string {
	const source: unknown = Object.hasOwn(document.sources, sourceId)
		? document.sources[sourceId]
		: undefined;
	if (!isRecord(source)) return '';
	if (source.redacted === true) return m.reader_source_removed();
	if (!isRecord(source.csl)) return collectStrings(source).join(' ');
	return formatCitation(source.csl)
		.map((segment) => segment.text)
		.join('');
}

function describeInlines(content: unknown, { numbers }: OutlineContext): string {
	return listRecords(content)
		.map((inline) => {
			if (inline.type === 'text') return typeof inline.text === 'string' ? inline.text : '';
			if (inline.type === 'redaction') return m.reader_inline_removed();
			if (inline.type !== 'citation') return collectStrings(inline).join(' ');
			const cited = Array.isArray(inline.sources) ? inline.sources.map(readId) : [];
			return `[${cited.map((sourceId) => numbers.get(sourceId) ?? '?').join(', ')}]`;
		})
		.join('')
		.trim();
}

function isOnlyRemoved(...contents: unknown[]): boolean {
	const inlines = contents
		.flatMap(listRecords)
		.filter(
			({ type, text }) => type !== 'text' || (typeof text === 'string' && text.trim() !== '')
		);
	return inlines.length > 0 && inlines.every(({ type }) => type === 'redaction');
}

function listCitations(content: unknown, context: OutlineContext): OutlineItem[] {
	return listRecords(content)
		.filter((inline) => inline.type === 'citation')
		.map((citation) => {
			const sources = Array.isArray(citation.sources) ? citation.sources.map(readId) : [];
			const texts = sources.map((sourceId) => describeSource(context.document, sourceId));
			const locator = typeof citation.locator === 'string' ? citation.locator : '';
			return createItem(readId(citation.id), 'citation', joinTexts([...texts, locator]));
		});
}

function createContentItem(
	id: string,
	kind: ElementKind,
	content: unknown,
	context: OutlineContext
): OutlineItem {
	return createItem(
		id,
		kind,
		describeInlines(content, context),
		listCitations(content, context),
		!isOnlyRemoved(content)
	);
}

function outlineBlock(block: ElementRecord, context: OutlineContext): OutlineItem {
	const id = readId(block.id);
	if (block.type === 'paragraph') return createContentItem(id, 'paragraph', block.content, context);
	if (block.type !== 'list') {
		return createItem(id, 'unknown', collectStrings(block).join(' '), [], false);
	}
	const items = listRecords(block.items).map((item) =>
		createContentItem(readId(item.id), 'list-item', item.content, context)
	);
	return createItem(id, 'list', '', items, items.some(isRemovable));
}

function outlineText(id: NodeId, node: DocumentNode, context: OutlineContext): OutlineItem {
	const blocks = listRecords(node.blocks).map((block) => outlineBlock(block, context));
	const [only] = blocks;
	if (blocks.length === 1 && only.kind !== 'unknown') return { ...only, aliases: [id] };
	return createItem(id, 'text', '', blocks);
}

function outlineFacts(id: NodeId, node: DocumentNode, context: OutlineContext): OutlineItem {
	const entries = listRecords(node.entries).map(({ id: entryId, label, value }) =>
		createItem(
			readId(entryId),
			'fact',
			`${describeInlines(label, context)}: ${describeInlines(value, context)}`,
			[...listCitations(label, context), ...listCitations(value, context)],
			!isOnlyRemoved(label, value)
		)
	);
	return createItem(id, 'facts', '', entries);
}

function outlineChildren(id: NodeId, context: OutlineContext): OutlineItem[] {
	return (context.tree.children.get(id) ?? []).map((childId) => outlineNode(childId, context));
}

function outlineNode(id: NodeId, context: OutlineContext): OutlineItem {
	const node = context.document.nodes[id];
	switch (node.type) {
		case 'heading':
			return createContentItem(id, 'heading', node.content, context);
		case 'text':
			return outlineText(id, node, context);
		case 'facts':
			return outlineFacts(id, node, context);
		case 'figure': {
			const alt = typeof node.alt === 'string' ? node.alt : '';
			const text = joinTexts([alt, describeInlines(node.caption, context)]);
			const item = createItem(id, 'figure', text, listCitations(node.caption, context));
			return { ...item, mediaId: readId(node.media) || undefined };
		}
		case 'section':
		case 'group':
			return createItem(id, node.type, '', outlineChildren(id, context));
		case 'shape':
			return createItem(id, 'shape', '');
		case 'path':
			return createItem(id, 'path', typeof node.alt === 'string' ? node.alt : '');
		case 'redacted':
			return createItem(id, 'removed', '', [], false);
		default:
			return createItem(
				id,
				'unknown',
				collectStrings(node).join(' '),
				outlineChildren(id, context)
			);
	}
}

export function buildDocumentOutline(document: ArticleDocument): DocumentOutline {
	const tree = buildDocumentTree(document);
	const context: OutlineContext = {
		document,
		tree,
		numbers: numberCitedSources(document, listReadingOrder(document, tree))
	};
	const content = tree.root === undefined ? [] : outlineChildren(tree.root, context);
	const isArticle = tree.root !== undefined && document.nodes[tree.root].type === 'article';
	const sources = Object.keys(document.sources).map((sourceId) =>
		createItem(
			sourceId,
			'source',
			describeSource(document, sourceId),
			[],
			document.sources[sourceId].redacted !== true
		)
	);
	return {
		content: content.map((item, index) =>
			isArticle && index === 0 && item.kind === 'heading' ? { ...item, kind: 'title' } : item
		),
		sources
	};
}

export function isRemovable(item: OutlineItem): boolean {
	return item.selectable || item.items.some(isRemovable);
}

export function listNestedIds(item: OutlineItem): string[] {
	return item.items.flatMap((nested) => [nested.id, ...listNestedIds(nested)]);
}

export function describeOutlineItem(item: OutlineItem): string {
	const nested = item.items.filter(({ kind }) => kind !== 'citation').map(describeOutlineItem);
	return joinTexts([item.text, ...nested]);
}

function collectItems(
	items: readonly OutlineItem[],
	ids: ReadonlySet<string>
): readonly OutlineItem[] {
	return items.flatMap((item) =>
		[item.id, ...item.aliases].some((id) => ids.has(id)) ? [item] : collectItems(item.items, ids)
	);
}

export function findOutlineItems(
	outline: DocumentOutline,
	ids: ReadonlySet<string>
): readonly OutlineItem[] {
	return [...collectItems(outline.content, ids), ...collectItems(outline.sources, ids)];
}

export function listOutlineMedia(items: readonly OutlineItem[]): OutlineItem[] {
	return items.flatMap((item) => [
		...(item.mediaId === undefined ? [] : [item]),
		...listOutlineMedia(item.items)
	]);
}

const KIND_LABELS: Record<ElementKind, () => string> = {
	title: m.console_redaction_kind_title,
	heading: m.console_redaction_kind_heading,
	section: m.console_redaction_kind_section,
	group: m.console_redaction_kind_group,
	text: m.console_redaction_kind_text,
	paragraph: m.console_redaction_kind_paragraph,
	list: m.console_redaction_kind_list,
	'list-item': m.console_redaction_kind_list_item,
	figure: m.console_redaction_kind_figure,
	facts: m.console_redaction_kind_facts,
	fact: m.console_redaction_kind_fact,
	shape: m.console_redaction_kind_shape,
	path: m.console_redaction_kind_path,
	citation: m.console_redaction_kind_citation,
	source: m.console_redaction_kind_source,
	removed: m.console_redaction_kind_removed,
	unknown: m.console_redaction_kind_unknown
};

export function describeElementKind(kind: ElementKind): string {
	return KIND_LABELS[kind]();
}
