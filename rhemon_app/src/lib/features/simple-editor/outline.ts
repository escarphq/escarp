// SPDX-License-Identifier: AGPL-3.0-only

import { deriveHeadingLevels, type HeadingLevel } from '#lib/features/documents/headings.ts';
import type { DocumentTree } from '#lib/features/documents/tree.ts';
import type { ArticleDocument, DocumentNode, NodeId } from '#lib/features/documents/types.ts';
import { canPerform } from '#lib/features/studio/elements/registry.ts';

export type BlockKind = 'text' | 'figure' | 'facts' | 'redacted';

interface RowBase {
	key: string;
	grouped: boolean;
}

export interface HeadingRow extends RowBase {
	kind: 'heading';
	id: NodeId;
	level: HeadingLevel;
	sectionId: NodeId | undefined;
}

export interface BlockRow extends RowBase {
	kind: BlockKind;
	id: NodeId;
}

export interface UneditableRow extends RowBase {
	kind: 'uneditable';
	ids: readonly NodeId[];
}

export type EditorRow = HeadingRow | BlockRow | UneditableRow;

const BLOCK_KINDS: ReadonlySet<string> = new Set<BlockKind>(['text', 'figure', 'facts']);
const DEFAULT_SECTION_LEVEL: HeadingLevel = 2;

function findBlockKind(node: DocumentNode): BlockKind | undefined {
	if (node.type === 'redacted') return 'redacted';
	if (!BLOCK_KINDS.has(node.type) || !canPerform(node, 'simple', 'editContent')) return undefined;
	return node.type as BlockKind;
}

export function findTitleId(document: ArticleDocument, tree: DocumentTree): NodeId | undefined {
	const first = tree.root === undefined ? undefined : tree.children.get(tree.root)?.[0];
	return first !== undefined && document.nodes[first].type === 'heading' ? first : undefined;
}

export function listEditorRows(document: ArticleDocument, tree: DocumentTree): EditorRow[] {
	const levels = deriveHeadingLevels(document, tree);
	const rows: EditorRow[] = [];

	function lock(id: NodeId, grouped: boolean) {
		const last = rows.at(-1);
		if (last?.kind === 'uneditable' && last.grouped === grouped) {
			rows[rows.length - 1] = { ...last, ids: [...last.ids, id] };
		} else {
			rows.push({ kind: 'uneditable', key: `uneditable-${id}`, ids: [id], grouped });
		}
	}

	function visit(id: NodeId, sectionId: NodeId | undefined, grouped: boolean) {
		const childIds = tree.children.get(id) ?? [];
		childIds.forEach((childId, index) => {
			const node = document.nodes[childId];
			if (node.type === 'heading' && index === 0) {
				const level = levels.get(childId) ?? DEFAULT_SECTION_LEVEL;
				rows.push({ kind: 'heading', key: childId, id: childId, level, sectionId, grouped });
				return;
			}
			if (node.type === 'section') {
				visit(childId, childId, grouped);
				return;
			}
			const kind = findBlockKind(node);
			if (kind) rows.push({ kind, key: childId, id: childId, grouped });
			else lock(childId, grouped);
			visit(childId, undefined, true);
		});
	}

	if (tree.root !== undefined) visit(tree.root, undefined, false);
	return rows;
}
