// SPDX-License-Identifier: AGPL-3.0-only

import { hasFreeLayout } from '#lib/features/documents/layout.ts';
import {
	moveNode,
	setNodeField,
	type InsertNodeOperation,
	type Operation
} from '#lib/features/documents/operations.ts';
import type {
	ArticleDocument,
	DocumentNode,
	NodeId,
	TextBlock
} from '#lib/features/documents/types.ts';
import { placeInsertion, type Insertion } from '#lib/features/studio/canvas/placement.ts';
import { DocumentOutline, type Place } from './structure.ts';
import { holdsPreservedBlocks } from './unknown-content.ts';

export type CreateId = () => NodeId;
export type SectionRank = 'section' | 'subsection';

export interface InsertionPoint {
	rowId: NodeId | undefined;
	blockIndex?: number;
}

export interface InsertionPlan {
	operations: readonly Operation[];
	nodeId: NodeId;
}

const HEADING_HEIGHT = 48;
const TEXT_HEIGHT = 32;
const FACTS_HEIGHT = 80;

interface SplitText {
	kept: TextBlock[];
	moved: TextBlock[];
}

function createParagraph(createId: CreateId): TextBlock {
	return { id: createId(), type: 'paragraph', content: [] };
}

export function createTextNode(createId: CreateId): DocumentNode {
	return { type: 'text', blocks: [createParagraph(createId)] };
}

function createSingleInsertion(
	label: string,
	nodeId: NodeId,
	node: DocumentNode,
	height: number
): Insertion {
	return {
		label,
		nodeId,
		nodes: { [nodeId]: node },
		placed: [{ id: nodeId, measure: ({ width }) => ({ width, height }) }]
	};
}

export function createTextInsertion(label: string, createId: CreateId): Insertion {
	return createSingleInsertion(label, createId(), createTextNode(createId), TEXT_HEIGHT);
}

export function createListInsertion(
	label: string,
	ordered: boolean,
	createId: CreateId
): Insertion {
	const items = [{ id: createId(), content: [] }];
	const list: TextBlock = { id: createId(), type: 'list', ordered, items };
	return createSingleInsertion(label, createId(), { type: 'text', blocks: [list] }, TEXT_HEIGHT);
}

export function createFactsInsertion(label: string, createId: CreateId): Insertion {
	const entries = [{ id: createId(), label: [], value: [] }];
	return createSingleInsertion(label, createId(), { type: 'facts', entries }, FACTS_HEIGHT);
}

function createSectionInsertion(label: string, createId: CreateId, withText: boolean): Insertion {
	const sectionId = createId();
	const headingId = createId();
	const textId = createId();
	const nodes: Record<NodeId, DocumentNode> = {
		[sectionId]: { type: 'section', children: withText ? [headingId, textId] : [headingId] },
		[headingId]: { type: 'heading', content: [] }
	};
	const placed: Insertion['placed'] = [
		{ id: headingId, measure: ({ width }) => ({ width, height: HEADING_HEIGHT }) }
	];
	if (!withText) return { label, nodeId: sectionId, nodes, placed };
	return {
		label,
		nodeId: sectionId,
		nodes: { ...nodes, [textId]: createTextNode(createId) },
		placed: [...placed, { id: textId, measure: ({ width }) => ({ width, height: TEXT_HEIGHT }) }]
	};
}

function isEmptyParagraph(block: TextBlock): boolean {
	return block.type === 'paragraph' && Array.isArray(block.content) && block.content.length === 0;
}

function splitText(
	outline: DocumentOutline,
	{ rowId, blockIndex }: InsertionPoint
): SplitText | undefined {
	if (rowId === undefined || blockIndex === undefined) return undefined;
	const node = outline.node(rowId);
	if (node?.type !== 'text' || outline.findOutermostUnit(rowId) !== rowId) return undefined;
	const blocks = node.blocks as TextBlock[];
	const kept = blocks.slice(0, blockIndex + 1);
	const moved = blocks.slice(blockIndex + 1);
	if (kept.length > 1 && isEmptyParagraph(kept[kept.length - 1])) kept.pop();
	const movable =
		!hasFreeLayout(outline.document.nodes[outline.document.root]) && !holdsPreservedBlocks(moved);
	if (movable) return { kept, moved };
	return moved.length === 0 ? { kept, moved } : undefined;
}

function positionInsertion(
	document: ArticleDocument,
	insertion: Insertion,
	place: Place
): InsertNodeOperation | undefined {
	const [operation] = placeInsertion(document, insertion).operations;
	if (operation?.type !== 'insertNode') return undefined;
	return { ...operation, parentId: place.parentId, index: place.index };
}

function insertRemainder(split: SplitText | undefined, place: Place, createId: CreateId) {
	if (!split || split.moved.length === 0) return [];
	const nodeId = createId();
	const node: DocumentNode = { type: 'text', blocks: split.moved };
	const operation: InsertNodeOperation = {
		type: 'insertNode',
		...place,
		nodeId,
		nodes: { [nodeId]: node }
	};
	return [operation];
}

function shortenText(
	outline: DocumentOutline,
	split: SplitText | undefined,
	rowId: NodeId | undefined
) {
	if (!split || rowId === undefined) return [];
	const blocks = outline.document.nodes[rowId].blocks as TextBlock[];
	return split.kept.length === blocks.length ? [] : [setNodeField(rowId, 'blocks', split.kept)];
}

export function planInsertion(
	document: ArticleDocument,
	insertion: Insertion,
	point: InsertionPoint,
	createId: CreateId
): InsertionPlan | undefined {
	const outline = new DocumentOutline(document);
	const place = outline.placeAfter(point.rowId);
	const operation = positionInsertion(document, insertion, place);
	if (!operation) return undefined;
	const split = splitText(outline, point);
	return {
		nodeId: insertion.nodeId,
		operations: [
			...shortenText(outline, split, point.rowId),
			operation,
			...insertRemainder(split, { ...place, index: place.index + 1 }, createId)
		]
	};
}

function findSectionTarget(outline: DocumentOutline, place: Place, rank: SectionRank) {
	const { parentId, index } = place;
	const siblings = outline.childrenOf(parentId);
	const nested = rank === 'subsection' || !outline.isSection(parentId);
	if (!nested) {
		const parentPlace = outline.placeOf(parentId) as Place;
		return {
			target: { parentId: parentPlace.parentId, index: parentPlace.index + 1 },
			followers: siblings.slice(index)
		};
	}
	const rest = siblings.slice(index);
	const nextSection = rest.findIndex((id) => outline.isSection(id));
	return { target: place, followers: nextSection === -1 ? rest : rest.slice(0, nextSection) };
}

export function planSectionInsertion(
	document: ArticleDocument,
	label: string,
	rank: SectionRank,
	point: InsertionPoint,
	createId: CreateId
): InsertionPlan | undefined {
	const outline = new DocumentOutline(document);
	const { target, followers } = findSectionTarget(outline, outline.placeAfter(point.rowId), rank);
	const split = splitText(outline, point);
	const continues = followers.length > 0 || (split !== undefined && split.moved.length > 0);
	const insertion = createSectionInsertion(label, createId, !continues);
	const operation = positionInsertion(document, insertion, target);
	if (!operation) return undefined;
	const { nodeId } = insertion;
	const remainder = insertRemainder(split, { parentId: nodeId, index: 1 }, createId);
	const start = 1 + remainder.length;
	return {
		nodeId,
		operations: [
			...shortenText(outline, split, point.rowId),
			operation,
			...remainder,
			...followers.map((id, offset) => moveNode(id, nodeId, start + offset))
		]
	};
}

export function canInsertSubsection(
	document: ArticleDocument,
	point: InsertionPoint,
	maxDepth: number
): boolean {
	const outline = new DocumentOutline(document);
	const { parentId } = outline.placeAfter(point.rowId);
	return outline.isSection(parentId) && outline.sectionDepth(parentId) < maxDepth;
}

export function planJoin(document: ArticleDocument, id: NodeId): Operation[] | undefined {
	const outline = new DocumentOutline(document);
	const place = outline.placeOf(id);
	if (!place) return undefined;
	const previousId = outline.childrenOf(place.parentId)[place.index - 1];
	const node = document.nodes[id];
	const previous = previousId === undefined ? undefined : document.nodes[previousId];
	if (node.type !== 'text' || previous?.type !== 'text') return undefined;
	const blocks = node.blocks as TextBlock[];
	const free = hasFreeLayout(document.nodes[document.root]);
	if (free || outline.findOutermostUnit(id) !== id || holdsPreservedBlocks(blocks)) {
		return undefined;
	}
	const joined = [...(previous.blocks as TextBlock[]), ...blocks];
	return [{ type: 'deleteNode', nodeId: id }, setNodeField(previousId, 'blocks', joined)];
}

export function isEmptyText(node: DocumentNode): boolean {
	if (node.type !== 'text') return false;
	const blocks = node.blocks as TextBlock[];
	return blocks.length === 1 && isEmptyParagraph(blocks[0]);
}
