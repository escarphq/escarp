// SPDX-License-Identifier: AGPL-3.0-only

import { isRedactedSource } from './citations.ts';
import { buildDocumentTree } from './tree.ts';
import type {
	ArticleDocument,
	Breakpoint,
	DocumentNode,
	Frame,
	NodeId,
	Source,
	SourceId
} from './types.ts';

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

export interface SetSourceOperation {
	type: 'setSource';
	nodeId?: undefined;
	sourceId: SourceId;
	source: Source | undefined;
}

export type Operation =
	| SetFrameOperation
	| SetNodeFieldOperation
	| InsertNodeOperation
	| DeleteNodeOperation
	| MoveNodeOperation
	| SetSourceOperation;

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

export function setSource(sourceId: SourceId, source: Source | undefined): SetSourceOperation {
	return { type: 'setSource', sourceId, source };
}

function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === 'object' && value !== null && !Array.isArray(value);
}

interface DocumentIndex {
	children: Map<NodeId, readonly NodeId[]>;
	parents: Map<NodeId, NodeId>;
}

interface WorkingDocument {
	document: ArticleDocument;
	index: DocumentIndex | undefined;
}

function startWorking(document: ArticleDocument): WorkingDocument {
	return { document: { ...document, nodes: { ...document.nodes } }, index: undefined };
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

function requireIndex(working: WorkingDocument): DocumentIndex {
	if (working.index) return working.index;
	const tree = buildDocumentTree(working.document);
	const parents = new Map<NodeId, NodeId>();
	for (const [parentId, childIds] of tree.children) {
		for (const childId of childIds) parents.set(childId, parentId);
	}
	working.index = { children: new Map(tree.children), parents };
	return working.index;
}

function findParent(index: DocumentIndex, id: NodeId): NodeId {
	const parentId = index.parents.get(id);
	if (parentId === undefined) {
		throw new OperationError(`Node ${id} is not attached to the document`);
	}
	return parentId;
}

function listSubtree(index: DocumentIndex, id: NodeId): NodeId[] {
	const ids = [id];
	for (let position = 0; position < ids.length; position += 1) {
		ids.push(...(index.children.get(ids[position]) ?? []));
	}
	return ids;
}

function storeNode(document: ArticleDocument, id: NodeId, node: DocumentNode) {
	Object.defineProperty(document.nodes, id, {
		value: node,
		writable: true,
		enumerable: true,
		configurable: true
	});
}

function withChildren(node: DocumentNode, children: NodeId[]): DocumentNode {
	return { ...node, children };
}

function omitField<Value extends Record<string, unknown>>(record: Value, field: string): Value {
	const copy = { ...record };
	delete copy[field];
	return copy;
}

function applySetFrame(working: WorkingDocument, operation: SetFrameOperation): Operation {
	const { nodeId, breakpoint, frame } = operation;
	const node = requireNode(working.document, nodeId);
	const frames: Record<string, unknown> = isRecord(node.frames) ? node.frames : {};
	const previous = frames[breakpoint] as Frame | undefined;
	const nextFrames =
		frame === undefined ? omitField(frames, breakpoint) : { ...frames, [breakpoint]: frame };
	const nextNode =
		Object.keys(nextFrames).length === 0
			? omitField(node, 'frames')
			: { ...node, frames: nextFrames };
	storeNode(working.document, nodeId, nextNode);
	return setFrame(nodeId, breakpoint, previous);
}

function applySetNodeField(working: WorkingDocument, operation: SetNodeFieldOperation): Operation {
	const { nodeId, field, value } = operation;
	if (STRUCTURAL_FIELDS.has(field)) throw new OperationError(`Field ${field} is structural`);
	const node = requireNode(working.document, nodeId);
	const previous = Object.hasOwn(node, field) ? node[field] : undefined;
	const nextNode = value === undefined ? omitField(node, field) : { ...node, [field]: value };
	storeNode(working.document, nodeId, nextNode);
	return setNodeField(nodeId, field, previous);
}

function applyInsertNode(working: WorkingDocument, operation: InsertNodeOperation): Operation {
	const { document } = working;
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
	for (const [id, node] of Object.entries(nodes)) storeNode(document, id, node);
	storeNode(document, parentId, withChildren(parent, children.toSpliced(index, 0, nodeId)));
	working.index = undefined;
	return deleteNode(nodeId);
}

function applyDeleteNode(working: WorkingDocument, operation: DeleteNodeOperation): Operation {
	const { document } = working;
	const { nodeId } = operation;
	if (nodeId === document.root) throw new OperationError('The root node cannot be deleted');
	requireNode(document, nodeId);
	const index = requireIndex(working);
	const parentId = findParent(index, nodeId);
	const parent = document.nodes[parentId];
	const children = requireChildren(parent, parentId);
	const position = children.indexOf(nodeId);
	const removedNodes: Record<NodeId, DocumentNode> = {};
	for (const id of listSubtree(index, nodeId)) {
		removedNodes[id] = document.nodes[id];
		delete document.nodes[id];
		index.children.delete(id);
		index.parents.delete(id);
	}
	storeNode(document, parentId, withChildren(parent, children.toSpliced(position, 1)));
	index.children.set(
		parentId,
		(index.children.get(parentId) ?? []).filter((id) => id !== nodeId)
	);
	return { type: 'insertNode', parentId, index: position, nodeId, nodes: removedNodes };
}

function applyMoveNode(working: WorkingDocument, operation: MoveNodeOperation): Operation {
	const { document } = working;
	const { nodeId, parentId, index: targetIndex } = operation;
	if (nodeId === document.root) throw new OperationError('The root node cannot be moved');
	const index = requireIndex(working);
	if (listSubtree(index, nodeId).includes(parentId)) {
		throw new OperationError(`Node ${nodeId} cannot move into its own subtree`);
	}
	const previousParentId = findParent(index, nodeId);
	const previousParent = document.nodes[previousParentId];
	const previousChildren = requireChildren(previousParent, previousParentId);
	const previousIndex = previousChildren.indexOf(nodeId);
	storeNode(
		document,
		previousParentId,
		withChildren(previousParent, previousChildren.toSpliced(previousIndex, 1))
	);
	const parent = requireNode(document, parentId);
	const children = requireChildren(parent, parentId);
	if (!Number.isInteger(targetIndex) || targetIndex < 0 || targetIndex > children.length) {
		throw new OperationError(`Index ${targetIndex} is outside the children of ${parentId}`);
	}
	storeNode(document, parentId, withChildren(parent, children.toSpliced(targetIndex, 0, nodeId)));
	const detachedChildren = (index.children.get(previousParentId) ?? []).filter(
		(id) => id !== nodeId
	);
	index.children.set(previousParentId, detachedChildren);
	const siblings = index.children.get(parentId) ?? [];
	index.children.set(
		parentId,
		siblings.toSpliced(Math.min(targetIndex, siblings.length), 0, nodeId)
	);
	index.parents.set(nodeId, parentId);
	if (parentId !== document.root && !index.parents.has(parentId)) working.index = undefined;
	return moveNode(nodeId, previousParentId, previousIndex);
}

function applySetSource(working: WorkingDocument, operation: SetSourceOperation): Operation {
	const { document } = working;
	const { sourceId, source } = operation;
	if (isRedactedSource(document, sourceId)) {
		throw new OperationError(`Source ${sourceId} was removed and cannot be changed`);
	}
	const previous = Object.hasOwn(document.sources, sourceId)
		? document.sources[sourceId]
		: undefined;
	const sources = omitField(document.sources, sourceId);
	if (source !== undefined) {
		Object.defineProperty(sources, sourceId, {
			value: source,
			writable: true,
			enumerable: true,
			configurable: true
		});
	}
	document.sources = sources;
	return setSource(sourceId, previous);
}

function applyToWorking(working: WorkingDocument, operation: Operation): Operation {
	switch (operation.type) {
		case 'setFrame':
			return applySetFrame(working, operation);
		case 'setNodeField':
			return applySetNodeField(working, operation);
		case 'insertNode':
			return applyInsertNode(working, operation);
		case 'deleteNode':
			return applyDeleteNode(working, operation);
		case 'moveNode':
			return applyMoveNode(working, operation);
		case 'setSource':
			return applySetSource(working, operation);
	}
}

export function applyOperation(document: ArticleDocument, operation: Operation): AppliedOperation {
	const working = startWorking(document);
	const inverse = applyToWorking(working, operation);
	return { document: working.document, inverse };
}

export function applyTransaction(
	document: ArticleDocument,
	transaction: Transaction
): AppliedTransaction {
	if (transaction.operations.length === 0) {
		return { document, inverse: { label: transaction.label, operations: [] } };
	}
	const working = startWorking(document);
	const inverseOperations: Operation[] = [];
	for (const operation of transaction.operations) {
		inverseOperations.push(applyToWorking(working, operation));
	}
	return {
		document: working.document,
		inverse: { label: transaction.label, operations: inverseOperations.reverse() }
	};
}
