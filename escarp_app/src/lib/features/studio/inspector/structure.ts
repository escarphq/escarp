// SPDX-License-Identifier: AGPL-3.0-only

import { toPlainText } from '#lib/features/documents/content.ts';
import {
	deriveHeadingLevels,
	findSectionHeading,
	type HeadingLevel
} from '#lib/features/documents/headings.ts';
import { listReadingOrder, type DocumentTree } from '#lib/features/documents/tree.ts';
import type { ArticleDocument, NodeId } from '#lib/features/documents/types.ts';

export interface NodeStructure {
	readingPosition: number | undefined;
	readingCount: number;
	sectionDepth: number;
	sectionTitle: string | undefined;
	headingLevel: HeadingLevel | undefined;
}

const STRUCTURAL_TYPES: ReadonlySet<string> = new Set(['article', 'profile', 'section']);

function listAncestors(tree: DocumentTree, id: NodeId): NodeId[] {
	const parents = new Map<NodeId, NodeId>();
	for (const [parentId, childIds] of tree.children) {
		for (const childId of childIds) parents.set(childId, parentId);
	}
	const ancestors: NodeId[] = [];
	for (let current = parents.get(id); current !== undefined; current = parents.get(current)) {
		ancestors.push(current);
	}
	return ancestors;
}

export function describeNodeStructure(
	document: ArticleDocument,
	tree: DocumentTree,
	id: NodeId
): NodeStructure {
	const sections = listAncestors(tree, id).filter(
		(ancestorId) => document.nodes[ancestorId].type === 'section'
	);
	const [nearestSection] = sections;
	const sectionHeading =
		nearestSection === undefined ? undefined : findSectionHeading(document, tree, nearestSection);
	const readingOrder = listReadingOrder(document, tree).filter(
		(nodeId) => !STRUCTURAL_TYPES.has(document.nodes[nodeId].type)
	);
	const index = readingOrder.indexOf(id);
	return {
		readingPosition: index === -1 ? undefined : index + 1,
		readingCount: readingOrder.length,
		sectionDepth: sections.length,
		sectionTitle:
			sectionHeading === undefined
				? undefined
				: toPlainText(document.nodes[sectionHeading].content),
		headingLevel: deriveHeadingLevels(document, tree).get(id)
	};
}
