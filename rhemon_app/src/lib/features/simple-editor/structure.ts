// SPDX-License-Identifier: AGPL-3.0-only

import { MAX_SECTION_DEPTH } from '#lib/features/documents/limits.ts';
import { deleteNode, moveNode, type Operation } from '#lib/features/documents/operations.ts';
import { buildDocumentTree } from '#lib/features/documents/tree.ts';
import type { ArticleDocument, DocumentNode, NodeId } from '#lib/features/documents/types.ts';
import { canPerform, isUneditable } from '#lib/features/studio/elements/registry.ts';
import type { EditorRow } from './outline.ts';
import { holdsPreservedContent } from './unknown-content.ts';

export type Direction = 'up' | 'down';

export interface Place {
	parentId: NodeId;
	index: number;
}

const SECTION_PARENTS: ReadonlySet<string> = new Set(['article', 'section']);

export class DocumentOutline {
	readonly document: ArticleDocument;
	readonly #children: ReadonlyMap<NodeId, readonly NodeId[]>;
	readonly #order: readonly NodeId[];
	readonly #parents = new Map<NodeId, NodeId>();

	constructor(document: ArticleDocument) {
		this.document = document;
		const tree = buildDocumentTree(document);
		this.#children = tree.children;
		this.#order = tree.order;
		for (const [parentId, childIds] of tree.children) {
			for (const childId of childIds) this.#parents.set(childId, parentId);
		}
	}

	node(id: NodeId): DocumentNode | undefined {
		return this.#parents.has(id) || id === this.document.root ? this.document.nodes[id] : undefined;
	}

	childrenOf(id: NodeId): readonly NodeId[] {
		return this.#children.get(id) ?? [];
	}

	parentOf(id: NodeId): NodeId | undefined {
		return this.#parents.get(id);
	}

	placeOf(id: NodeId): Place | undefined {
		const parentId = this.parentOf(id);
		if (parentId === undefined) return undefined;
		return { parentId, index: this.childrenOf(parentId).indexOf(id) };
	}

	isSection(id: NodeId | undefined): boolean {
		return id !== undefined && this.node(id)?.type === 'section';
	}

	isTitle(id: NodeId): boolean {
		return this.childrenOf(this.document.root)[0] === id;
	}

	isLeadingHeading(id: NodeId): boolean {
		const place = this.placeOf(id);
		return place?.index === 0 && this.node(id)?.type === 'heading';
	}

	listSubtree(id: NodeId): NodeId[] {
		const ids = [id];
		for (let position = 0; position < ids.length; position += 1) {
			ids.push(...this.childrenOf(ids[position]));
		}
		return ids;
	}

	isLocked(id: NodeId): boolean {
		for (let current: NodeId | undefined = id; current; current = this.parentOf(current)) {
			if (this.node(current)?.locked === true) return true;
		}
		return false;
	}

	holdsLock(id: NodeId): boolean {
		return (
			this.isLocked(id) || this.listSubtree(id).some((member) => this.node(member)?.locked === true)
		);
	}

	findSection(id: NodeId): NodeId | undefined {
		for (let current: NodeId | undefined = id; current; current = this.parentOf(current)) {
			if (this.isSection(current)) return current;
		}
		return undefined;
	}

	findOutermostUnit(id: NodeId): NodeId {
		let unit = id;
		for (let parent = this.parentOf(id); parent; parent = this.parentOf(parent)) {
			if (SECTION_PARENTS.has(this.document.nodes[parent].type)) break;
			unit = parent;
		}
		return unit;
	}

	sectionDepth(id: NodeId): number {
		let depth = 0;
		for (let current: NodeId | undefined = id; current; current = this.parentOf(current)) {
			if (this.isSection(current)) depth += 1;
		}
		return depth;
	}

	sectionHeight(id: NodeId): number {
		const below = Math.max(0, ...this.childrenOf(id).map((child) => this.sectionHeight(child)));
		return below + (this.isSection(id) ? 1 : 0);
	}

	listUnits(): NodeId[] {
		return this.#order.filter((id) => {
			const parent = this.parentOf(id);
			if (parent === undefined || this.isSection(id)) return false;
			return SECTION_PARENTS.has(this.document.nodes[parent].type);
		});
	}

	endBefore(place: Place): Place {
		const previous = this.childrenOf(place.parentId)[place.index - 1];
		return this.isSection(previous) ? this.endOf(previous) : place;
	}

	endOf(containerId: NodeId): Place {
		const childIds = this.childrenOf(containerId);
		return this.endBefore({ parentId: containerId, index: childIds.length });
	}

	placeAfter(id: NodeId | undefined): Place {
		if (id === undefined || this.node(id) === undefined || id === this.document.root) {
			return this.endOf(this.document.root);
		}
		const { parentId, index } = this.placeOf(this.findOutermostUnit(id)) as Place;
		return { parentId, index: index + 1 };
	}
}

function moveTo(outline: DocumentOutline, id: NodeId, target: Place): Operation {
	const current = outline.placeOf(id);
	const shifts = current?.parentId === target.parentId && current.index < target.index;
	return moveNode(id, target.parentId, shifts ? target.index - 1 : target.index);
}

export function isRowLocked(outline: DocumentOutline, row: EditorRow): boolean {
	if (row.kind === 'uneditable') return row.ids.some((id) => outline.isLocked(id));
	if (row.kind === 'heading' && row.sectionId !== undefined) {
		return outline.isLocked(row.sectionId) || outline.isLocked(row.id);
	}
	return outline.isLocked(row.id);
}

export function listProtectedNodes(outline: DocumentOutline, id: NodeId): NodeId[] {
	return outline.listSubtree(id).filter((member) => {
		const node = outline.document.nodes[member];
		if (holdsPreservedContent(node)) return true;
		return !canPerform(node, 'simple', 'delete') && !outline.isLeadingHeading(member);
	});
}

export function canDelete(outline: DocumentOutline, id: NodeId): boolean {
	const node = outline.node(id);
	if (!node || id === outline.document.root || outline.isLeadingHeading(id)) return false;
	if (outline.holdsLock(id)) return false;
	return listProtectedNodes(outline, id).length === 0;
}

export function planDeletion(outline: DocumentOutline, id: NodeId): Operation[] | undefined {
	return canDelete(outline, id) ? [deleteNode(id)] : undefined;
}

function findNeighbour(
	outline: DocumentOutline,
	units: readonly NodeId[],
	position: number,
	direction: Direction
): NodeId | undefined {
	const step = direction === 'up' ? -1 : 1;
	const isUneditableUnit = (index: number) => {
		const id = units.at(index);
		return index >= 0 && id !== undefined && isUneditable(outline.document.nodes[id], 'simple');
	};
	let index = position + step;
	while (isUneditableUnit(index) && isUneditableUnit(index + step)) index += step;
	return index < 0 ? undefined : units.at(index);
}

export function planBlockMove(
	outline: DocumentOutline,
	id: NodeId,
	direction: Direction
): Operation[] | undefined {
	const units = outline.listUnits();
	const position = units.indexOf(id);
	if (position === -1 || outline.isLeadingHeading(id) || outline.isLocked(id)) return undefined;
	const neighbour = findNeighbour(outline, units, position, direction);
	if (neighbour === undefined || outline.isTitle(neighbour)) return undefined;
	const place = outline.placeOf(neighbour);
	if (!place) return undefined;
	if (!outline.isLeadingHeading(neighbour)) {
		const index = direction === 'up' ? place.index : place.index + 1;
		return [moveTo(outline, id, { parentId: place.parentId, index })];
	}
	if (direction === 'down') return [moveTo(outline, id, { parentId: place.parentId, index: 1 })];
	const sectionPlace = outline.placeOf(place.parentId);
	return sectionPlace && [moveTo(outline, id, outline.endBefore(sectionPlace))];
}

function findSectionPlace(outline: DocumentOutline, sectionId: NodeId): Place | undefined {
	const place = outline.placeOf(sectionId);
	if (!place || !outline.isSection(sectionId) || outline.isLocked(sectionId)) return undefined;
	return SECTION_PARENTS.has(outline.document.nodes[place.parentId].type) ? place : undefined;
}

export function planSectionMove(
	outline: DocumentOutline,
	sectionId: NodeId,
	direction: Direction
): Operation[] | undefined {
	const place = findSectionPlace(outline, sectionId);
	if (!place) return undefined;
	const siblings = outline.childrenOf(place.parentId);
	const candidates =
		direction === 'up' ? siblings.slice(0, place.index).reverse() : siblings.slice(place.index + 1);
	const neighbour = candidates.find((id) => outline.isSection(id));
	if (neighbour === undefined) return undefined;
	const index = siblings.indexOf(neighbour) + (direction === 'up' ? 0 : 1);
	return [moveTo(outline, sectionId, { parentId: place.parentId, index })];
}

export function planSectionIndent(
	outline: DocumentOutline,
	sectionId: NodeId
): Operation[] | undefined {
	const place = findSectionPlace(outline, sectionId);
	if (!place) return undefined;
	const before = outline.childrenOf(place.parentId).slice(0, place.index);
	const target = before.findLast((id) => outline.isSection(id));
	if (target === undefined) return undefined;
	const depth = outline.sectionDepth(target) + outline.sectionHeight(sectionId);
	if (depth > MAX_SECTION_DEPTH || outline.isLocked(target)) return undefined;
	const start = outline.childrenOf(target).length;
	const moving = [...before.slice(before.indexOf(target) + 1), sectionId];
	if (moving.some((id) => outline.isLocked(id))) return undefined;
	return moving.map((id, offset) => moveNode(id, target, start + offset));
}

export function planSectionOutdent(
	outline: DocumentOutline,
	sectionId: NodeId
): Operation[] | undefined {
	const place = findSectionPlace(outline, sectionId);
	const parentPlace = place && findSectionPlace(outline, place.parentId);
	if (!parentPlace) return undefined;
	const followers = outline.childrenOf(place.parentId).slice(place.index + 1);
	if (outline.isLocked(place.parentId) || followers.some((id) => outline.isLocked(id))) {
		return undefined;
	}
	const start = outline.childrenOf(sectionId).length;
	return [
		...followers.map((id, offset) => moveNode(id, sectionId, start + offset)),
		moveNode(sectionId, parentPlace.parentId, parentPlace.index + 1)
	];
}

export function planHeadingRemoval(
	outline: DocumentOutline,
	sectionId: NodeId
): Operation[] | undefined {
	const place = findSectionPlace(outline, sectionId);
	if (!place) return undefined;
	const [headingId, ...content] = outline.childrenOf(sectionId);
	const heading = outline.document.nodes[headingId];
	if (heading?.type !== 'heading' || holdsPreservedContent(heading)) return undefined;
	if (outline.holdsLock(sectionId)) return undefined;
	const previous = outline.childrenOf(place.parentId)[place.index - 1];
	const target = outline.isSection(previous)
		? { parentId: previous, index: outline.childrenOf(previous).length }
		: place;
	return [
		...content.map((id, offset) => moveNode(id, target.parentId, target.index + offset)),
		deleteNode(sectionId)
	];
}
