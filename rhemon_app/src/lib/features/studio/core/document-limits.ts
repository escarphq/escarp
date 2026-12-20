// SPDX-License-Identifier: AGPL-3.0-only

import {
	MAX_CONTENT_ITEMS,
	MAX_FRAME_Z,
	MAX_INLINE_ELEMENTS,
	MAX_NODES,
	MAX_SECTION_DEPTH,
	MAX_TEXT_RUN_LENGTH,
	MAX_TREE_DEPTH,
	MIN_FRAME_Z
} from '#lib/features/documents/limits.ts';
import { countPathPoints, MAX_DOCUMENT_PATH_POINTS } from '#lib/features/documents/paths.ts';
import type { ArticleDocument, DocumentNode, NodeId } from '#lib/features/documents/types.ts';

export type DocumentLimitKind =
	'nodes' | 'depth' | 'sectionDepth' | 'items' | 'inline' | 'text' | 'layers' | 'pathPoints';

export interface DocumentLimitProblem {
	kind: DocumentLimitKind;
}

const DESCRIPTIONS: Readonly<Record<DocumentLimitKind, string>> = {
	nodes: `The document would have more than ${MAX_NODES.toLocaleString('en')} elements.`,
	depth: `Elements would be nested more than ${MAX_TREE_DEPTH} levels deep.`,
	sectionDepth: `Sections would be nested more than ${MAX_SECTION_DEPTH} levels deep.`,
	items: `The document would have more than ${MAX_CONTENT_ITEMS.toLocaleString('en')} paragraphs, list items and fact entries.`,
	inline: `A text would have more than ${MAX_INLINE_ELEMENTS.toLocaleString('en')} formatted parts.`,
	text: `A text run would be longer than ${MAX_TEXT_RUN_LENGTH.toLocaleString('en')} characters.`,
	pathPoints: `The drawings would have more than ${MAX_DOCUMENT_PATH_POINTS.toLocaleString('en')} points in total.`,
	layers:
		'The layer order of a canvas is full. Bring an element to the front to renumber the layers.'
};

const contentItemTotals = new WeakMap<ArticleDocument, number>();

export function describeDocumentLimitProblem({ kind }: DocumentLimitProblem): string {
	return `Not applied: ${DESCRIPTIONS[kind]}`;
}

function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === 'object' && value !== null;
}

function listRecords(value: unknown): Record<string, unknown>[] {
	return Array.isArray(value) ? value.filter(isRecord) : [];
}

function countContentItems(node: DocumentNode): number {
	if (node.type === 'facts') return listRecords(node.entries).length;
	if (node.type !== 'text' || !Array.isArray(node.blocks)) return 0;
	return node.blocks.reduce((count: number, block: unknown) => {
		const items = isRecord(block) && block.type === 'list' ? listRecords(block.items).length : 0;
		return count + 1 + items;
	}, 0);
}

function listInlineContents(node: DocumentNode): unknown[] {
	switch (node.type) {
		case 'heading':
			return [node.content];
		case 'figure':
			return [node.caption];
		case 'facts':
			return listRecords(node.entries).flatMap((entry) => [entry.label, entry.value]);
		case 'text':
			return listRecords(node.blocks).flatMap((block) =>
				block.type === 'list'
					? listRecords(block.items).map((item) => item.content)
					: [block.content]
			);
		default:
			return [];
	}
}

function isTextRunTooLong(inline: unknown): boolean {
	if (!isRecord(inline) || typeof inline.text !== 'string') return false;
	return inline.text.length > MAX_TEXT_RUN_LENGTH && [...inline.text].length > MAX_TEXT_RUN_LENGTH;
}

function countNodePathPoints(node: DocumentNode | undefined): number {
	return node?.type === 'path' && Array.isArray(node.points) ? node.points.length : 0;
}

function findContentViolation(node: DocumentNode | undefined): DocumentLimitKind | undefined {
	if (!node) return undefined;
	for (const content of listInlineContents(node)) {
		if (!Array.isArray(content)) continue;
		if (content.length > MAX_INLINE_ELEMENTS) return 'inline';
		if (content.some(isTextRunTooLong)) return 'text';
	}
	return undefined;
}

function hasFrameOutsideLayerRange(node: DocumentNode | undefined): boolean {
	if (!node || !isRecord(node.frames)) return false;
	return Object.values(node.frames).some(
		(frame) =>
			isRecord(frame) &&
			typeof frame.z === 'number' &&
			(frame.z < MIN_FRAME_Z || frame.z > MAX_FRAME_Z)
	);
}

function measureTree(document: ArticleDocument): { depth: number; sectionDepth: number } {
	let depth = 0;
	let sectionDepth = 0;
	const visited = new Set<NodeId>();
	const pending = [{ id: document.root, depth: 1, sections: 0 }];
	for (let entry = pending.pop(); entry; entry = pending.pop()) {
		const node = Object.hasOwn(document.nodes, entry.id) ? document.nodes[entry.id] : undefined;
		if (!node || visited.has(entry.id)) continue;
		visited.add(entry.id);
		const sections = entry.sections + (node.type === 'section' ? 1 : 0);
		depth = Math.max(depth, entry.depth);
		sectionDepth = Math.max(sectionDepth, sections);
		const children: unknown = node.children;
		if (!Array.isArray(children)) continue;
		for (const child of children) {
			if (typeof child === 'string') pending.push({ id: child, depth: entry.depth + 1, sections });
		}
	}
	return { depth, sectionDepth };
}

function findTreeProblem(
	before: ArticleDocument,
	after: ArticleDocument
): DocumentLimitKind | undefined {
	const next = measureTree(after);
	if (next.depth <= MAX_TREE_DEPTH && next.sectionDepth <= MAX_SECTION_DEPTH) return undefined;
	const previous = measureTree(before);
	if (next.depth > MAX_TREE_DEPTH && next.depth > previous.depth) return 'depth';
	if (next.sectionDepth > MAX_SECTION_DEPTH && next.sectionDepth > previous.sectionDepth) {
		return 'sectionDepth';
	}
	return undefined;
}

function countAllContentItems(document: ArticleDocument): number {
	const known = contentItemTotals.get(document);
	if (known !== undefined) return known;
	const total = Object.values(document.nodes).reduce(
		(count, node) => count + countContentItems(node),
		0
	);
	contentItemTotals.set(document, total);
	return total;
}

export function measureContentItemBudget(document: ArticleDocument, nodeId: NodeId): number {
	const node = Object.hasOwn(document.nodes, nodeId) ? document.nodes[nodeId] : undefined;
	const own = node ? countContentItems(node) : 0;
	return MAX_CONTENT_ITEMS - countAllContentItems(document) + own;
}

function countRemovedContentItems(before: ArticleDocument, after: ArticleDocument): number {
	return Object.keys(before.nodes).reduce(
		(count, id) =>
			Object.hasOwn(after.nodes, id) ? count : count + countContentItems(before.nodes[id]),
		0
	);
}

function hasTooManyContentItems(
	before: ArticleDocument,
	after: ArticleDocument,
	itemsAdded: number
): boolean {
	const change = itemsAdded - countRemovedContentItems(before, after);
	const total = countAllContentItems(before) + change;
	contentItemTotals.set(after, total);
	return change > 0 && total > MAX_CONTENT_ITEMS;
}

export function findDocumentLimitProblem(
	before: ArticleDocument,
	after: ArticleDocument
): DocumentLimitProblem | undefined {
	if (before.nodes === after.nodes) return undefined;
	let added = false;
	let restructured = false;
	let itemsAdded = 0;
	let pathPointsAdded = 0;
	for (const id of Object.keys(after.nodes)) {
		const node = after.nodes[id];
		const previous = Object.hasOwn(before.nodes, id) ? before.nodes[id] : undefined;
		if (node === previous) continue;
		added ||= previous === undefined;
		restructured ||= node.children !== previous?.children;
		itemsAdded += countContentItems(node) - (previous ? countContentItems(previous) : 0);
		pathPointsAdded += countNodePathPoints(node) - countNodePathPoints(previous);
		if (hasFrameOutsideLayerRange(node) && !hasFrameOutsideLayerRange(previous)) {
			return { kind: 'layers' };
		}
		const violation = findContentViolation(node);
		if (violation && violation !== findContentViolation(previous)) return { kind: violation };
	}
	const nodeCount = Object.keys(after.nodes).length;
	if (added && nodeCount > MAX_NODES && nodeCount > Object.keys(before.nodes).length) {
		return { kind: 'nodes' };
	}
	if (pathPointsAdded > 0 && countPathPoints(after) > MAX_DOCUMENT_PATH_POINTS) {
		return { kind: 'pathPoints' };
	}
	if (restructured) {
		const kind = findTreeProblem(before, after);
		if (kind) return { kind };
	}
	if (itemsAdded > 0 && hasTooManyContentItems(before, after, itemsAdded)) {
		return { kind: 'items' };
	}
	return undefined;
}
