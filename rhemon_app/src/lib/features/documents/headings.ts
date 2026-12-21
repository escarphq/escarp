// SPDX-License-Identifier: AGPL-3.0-only

import { listKnownInlines, toPlainText } from './content.ts';
import type { DocumentTree } from './tree.ts';
import type { ArticleDocument, NodeId } from './types.ts';

export type HeadingLevel = 1 | 2 | 3 | 4 | 5 | 6;

const LOWEST_HEADING_LEVEL = 6;

export interface ContentsEntry {
	headingId: NodeId;
	title: string;
	removed: boolean;
}

function sectionHeadingLevel(sectionDepth: number): HeadingLevel {
	return Math.min(Math.max(sectionDepth, 1) + 1, LOWEST_HEADING_LEVEL) as HeadingLevel;
}

export function deriveHeadingLevels(
	document: ArticleDocument,
	tree: DocumentTree
): Map<NodeId, HeadingLevel> {
	const levels = new Map<NodeId, HeadingLevel>();

	function assignLevels(id: NodeId, sectionDepth: number) {
		const depth = document.nodes[id].type === 'section' ? sectionDepth + 1 : sectionDepth;
		const childIds = tree.children.get(id) ?? [];
		childIds.forEach((childId, index) => {
			if (document.nodes[childId].type === 'heading') {
				const isTitle = id === tree.root && index === 0;
				levels.set(childId, isTitle ? 1 : sectionHeadingLevel(depth));
			}
			assignLevels(childId, depth);
		});
	}

	if (tree.root !== undefined) assignLevels(tree.root, 0);
	return levels;
}

export function findSectionHeading(
	document: ArticleDocument,
	tree: DocumentTree,
	sectionId: NodeId
): NodeId | undefined {
	const firstChildId = tree.children.get(sectionId)?.[0];
	if (firstChildId === undefined) return undefined;
	return document.nodes[firstChildId].type === 'heading' ? firstChildId : undefined;
}

export function listContents(document: ArticleDocument, tree: DocumentTree): ContentsEntry[] {
	const entries: ContentsEntry[] = [];

	function collectSections(id: NodeId) {
		for (const childId of tree.children.get(id) ?? []) {
			if (document.nodes[childId].type !== 'section') {
				collectSections(childId);
				continue;
			}
			const headingId = findSectionHeading(document, tree, childId);
			if (headingId === undefined) continue;
			const content = document.nodes[headingId].content;
			const title = toPlainText(content);
			const removed =
				title === '' && listKnownInlines(content).some((inline) => inline.type === 'redaction');
			entries.push({ headingId, title, removed });
		}
	}

	if (tree.root !== undefined) collectSections(tree.root);
	return entries;
}

export function findArticleTitle(document: ArticleDocument, tree: DocumentTree): string {
	const titleId = tree.root === undefined ? undefined : tree.children.get(tree.root)?.[0];
	if (titleId === undefined || document.nodes[titleId].type !== 'heading') return '';
	return toPlainText(document.nodes[titleId].content);
}
