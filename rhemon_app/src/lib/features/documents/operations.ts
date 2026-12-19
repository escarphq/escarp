// SPDX-License-Identifier: AGPL-3.0-only

import { buildDocumentTree, type DocumentTree } from './tree.ts';
import type { ArticleDocument, Breakpoint, DocumentNode, Frame, NodeId } from './types.ts';

export interface SetFrameOperation {
	type: 'setFrame';
	nodeId: NodeId;
	breakpoint: Breakpoint;
	frame: Frame | undefined;
}

export interface SetNodeFieldOperation {
	type: 'setNodeField';
	nodeId: NodeId;
	field: string;
	value: unknown;
}

export interface InsertNodeOperation {
	type: 'insertNode';
	parentId: NodeId;
	index: number;
	nodeId: NodeId;
	nodes: Readonly<Record<NodeId, DocumentNode>>;
}

export interface DeleteNodeOperation {
	type: 'deleteNode';
	nodeId: NodeId;
}

export interface MoveNodeOperation {
	type: 'moveNode';
	nodeId: NodeId;
	parentId: NodeId;
	index: number;
}

export type Operation =
	| SetFrameOperation
	| SetNodeFieldOperation
	| InsertNodeOperation
	| DeleteNodeOperation
	| MoveNodeOperation;

export interface Transaction {
	label: string;
	operations: readonly Operation[];
}

export interface AppliedOperation {
	document: ArticleDocument;
	inverse: Operation;
}

export interface AppliedTransaction {
	document: ArticleDocument;
	inverse: Transaction;
}

export class OperationError extends Error {
	override name = 'OperationError';
}

const STRUCTURAL_FIELDS: ReadonlySet<string> = new Set(['type', 'children', 'frames']);

export function setFrame(
	nodeId: NodeId,
	breakpoint: Breakpoint,
	frame: Frame | undefined
): SetFrameOperation {
	return { type: 'setFrame', nodeId, breakpoint, frame };
}

export function setNodeField(nodeId: NodeId, field: string, value: unknown): SetNodeFieldOperation {
	return { type: 'setNodeField', nodeId, field, value };
}

export function insertNode(
	parentId: NodeId,
	index: number,
	nodeId: NodeId,
	node: DocumentNode
): InsertNodeOperation {
	return { type: 'insertNode', parentId, index, nodeId, nodes: { [nodeId]: node } };
}

export function deleteNode(nodeId: NodeId): DeleteNodeOperation {
	return { type: 'deleteNode', nodeId };
}

export function moveNode(nodeId: NodeId, parentId: NodeId, index: number): MoveNodeOperation {
	return { type: 'moveNode', nodeId, parentId, index };
}

function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function requireNode(document: ArticleDocument, id: NodeId): DocumentNode {
	if (!Object.hasOwn(document.nodes, id)) throw new OperationError(`Unknown node ${id}`);
	return document.nodes[id];
}

function requireChildren(node: DocumentNode, id: NodeId): NodeId[] {
	const children: unknown = node.children;
	if (!Array.isArray(children)) throw new OperationError(`Node ${id} has no children`);
	return children as NodeId[];
}

function findParent(tree: DocumentTree, id: NodeId): NodeId {
	for (const [parentId, childIds] of tree.children) {
		if (childIds.includes(id)) return parentId;
	}
	throw new OperationError(`Node ${id} is not attached to the document`);
}

function listSubtree(tree: DocumentTree, id: NodeId): NodeId[] {
	const ids = [id];
	for (const childId of tree.children.get(id) ?? []) ids.push(...listSubtree(tree, childId));
	return ids;
}

function replaceNodes(
	document: ArticleDocument,
	replacements: Record<NodeId, DocumentNode>
): ArticleDocument {
	return { ...document, nodes: { ...document.nodes, ...replacements } };
}

function withChildren(node: DocumentNode, children: NodeId[]): DocumentNode {
	return { ...node, children };
}

function omitField<Value extends Record<string, unknown>>(record: Value, field: string): Value {
	const copy = { ...record };
	delete copy[field];
	return copy;
}

function applySetFrame(document: ArticleDocument, operation: SetFrameOperation): AppliedOperation {
	const { nodeId, breakpoint, frame } = operation;
	const node = requireNode(document, nodeId);
	const frames: Record<string, unknown> = isRecord(node.frames) ? node.frames : {};
	const previous = frames[breakpoint] as Frame | undefined;
	const nextFrames =
		frame === undefined ? omitField(frames, breakpoint) : { ...frames, [breakpoint]: frame };
	const nextNode =
		Object.keys(nextFrames).length === 0
			? omitField(node, 'frames')
			: { ...node, frames: nextFrames };
	return {
		document: replaceNodes(document, { [nodeId]: nextNode }),
		inverse: setFrame(nodeId, breakpoint, previous)
	};
}

function applySetNodeField(
	document: ArticleDocument,
	operation: SetNodeFieldOperation
): AppliedOperation {
	const { nodeId, field, value } = operation;
	if (STRUCTURAL_FIELDS.has(field)) throw new OperationError(`Field ${field} is structural`);
	const node = requireNode(document, nodeId);
	const previous = Object.hasOwn(node, field) ? node[field] : undefined;
	const nextNode = value === undefined ? omitField(node, field) : { ...node, [field]: value };
	return {
		document: replaceNodes(document, { [nodeId]: nextNode }),
		inverse: setNodeField(nodeId, field, previous)
	};
}

function applyInsertNode(
	document: ArticleDocument,
	operation: InsertNodeOperation
): AppliedOperation {
	const { parentId, index, nodeId, nodes } = operation;
	if (!Object.hasOwn(nodes, nodeId)) throw new OperationError(`Missing node ${nodeId}`);
	for (const id of Object.keys(nodes)) {
		if (Object.hasOwn(document.nodes, id)) throw new OperationError(`Node ${id} already exists`);
	}
	const parent = requireNode(document, parentId);
	const children = requireChildren(parent, parentId);
	if (!Number.isInteger(index) || index < 0 || index > children.length) {
		throw new OperationError(`Index ${index} is outside the children of ${parentId}`);
	}
	return {
		document: replaceNodes(document, {
			...nodes,
			[parentId]: withChildren(parent, children.toSpliced(index, 0, nodeId))
		}),
		inverse: deleteNode(nodeId)
	};
}

function applyDeleteNode(
	document: ArticleDocument,
	operation: DeleteNodeOperation
): AppliedOperation {
	const { nodeId } = operation;
	if (nodeId === document.root) throw new OperationError('The root node cannot be deleted');
	requireNode(document, nodeId);
	const tree = buildDocumentTree(document);
	const parentId = findParent(tree, nodeId);
	const parent = document.nodes[parentId];
	const children = requireChildren(parent, parentId);
	const index = children.indexOf(nodeId);
	const removedIds = listSubtree(tree, nodeId);
	const removedNodes: Record<NodeId, DocumentNode> = {};
	const nodes = {
		...document.nodes,
		[parentId]: withChildren(parent, children.toSpliced(index, 1))
	};
	for (const id of removedIds) {
		removedNodes[id] = document.nodes[id];
		delete nodes[id];
	}
	return {
		document: { ...document, nodes },
		inverse: { type: 'insertNode', parentId, index, nodeId, nodes: removedNodes }
	};
}

function applyMoveNode(document: ArticleDocument, operation: MoveNodeOperation): AppliedOperation {
	const { nodeId, parentId, index } = operation;
	if (nodeId === document.root) throw new OperationError('The root node cannot be moved');
	const tree = buildDocumentTree(document);
	if (listSubtree(tree, nodeId).includes(parentId)) {
		throw new OperationError(`Node ${nodeId} cannot move into its own subtree`);
	}
	const previousParentId = findParent(tree, nodeId);
	const previousParent = document.nodes[previousParentId];
	const previousChildren = requireChildren(previousParent, previousParentId);
	const previousIndex = previousChildren.indexOf(nodeId);
	const detached = replaceNodes(document, {
		[previousParentId]: withChildren(previousParent, previousChildren.toSpliced(previousIndex, 1))
	});
	const parent = requireNode(detached, parentId);
	const children = requireChildren(parent, parentId);
	if (!Number.isInteger(index) || index < 0 || index > children.length) {
		throw new OperationError(`Index ${index} is outside the children of ${parentId}`);
	}
	return {
		document: replaceNodes(detached, {
			[parentId]: withChildren(parent, children.toSpliced(index, 0, nodeId))
		}),
		inverse: moveNode(nodeId, previousParentId, previousIndex)
	};
}

export function applyOperation(document: ArticleDocument, operation: Operation): AppliedOperation {
	switch (operation.type) {
		case 'setFrame':
			return applySetFrame(document, operation);
		case 'setNodeField':
			return applySetNodeField(document, operation);
		case 'insertNode':
			return applyInsertNode(document, operation);
		case 'deleteNode':
			return applyDeleteNode(document, operation);
		case 'moveNode':
			return applyMoveNode(document, operation);
	}
}

export function applyTransaction(
	document: ArticleDocument,
	transaction: Transaction
): AppliedTransaction {
	let current = document;
	const inverseOperations: Operation[] = [];
	for (const operation of transaction.operations) {
		const applied = applyOperation(current, operation);
		current = applied.document;
		inverseOperations.unshift(applied.inverse);
	}
	return {
		document: current,
		inverse: { label: transaction.label, operations: inverseOperations }
	};
}
