// SPDX-License-Identifier: AGPL-3.0-only

import { toPlainText } from '#lib/features/documents/content.ts';
import type { DocumentTree } from '#lib/features/documents/tree.ts';
import type { ArticleDocument, NodeId } from '#lib/features/documents/types.ts';

export type StudioDocumentKind = 'article' | 'profile';

export interface StudioDocumentInfo {
	slug: string;
	title: string;
	kind: StudioDocumentKind;
}

export interface PlainTitle {
	text: string;
	editable: boolean;
}

export const UNTITLED = 'Untitled';

export function findTitleHeading(
	document: ArticleDocument,
	tree: DocumentTree
): NodeId | undefined {
	const id = tree.root === undefined ? undefined : tree.children.get(tree.root)?.[0];
	return id !== undefined && document.nodes[id]?.type === 'heading' ? id : undefined;
}

function isPlainRun(inline: unknown): boolean {
	if (typeof inline !== 'object' || inline === null) return false;
	const { type, text, marks, ...rest } = inline as Record<string, unknown>;
	const unmarked = marks === undefined || (Array.isArray(marks) && marks.length === 0);
	return type === 'text' && typeof text === 'string' && unmarked && Object.keys(rest).length === 0;
}

export function describePlainTitle(
	document: ArticleDocument,
	headingId: NodeId | undefined
): PlainTitle {
	if (headingId === undefined) return { text: '', editable: false };
	const content: unknown = document.nodes[headingId].content;
	const editable = Array.isArray(content) && content.every(isPlainRun);
	return { text: toPlainText(content), editable };
}
