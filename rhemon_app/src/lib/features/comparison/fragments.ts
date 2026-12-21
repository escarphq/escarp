// SPDX-License-Identifier: AGPL-3.0-only

import type { ArticleDocument, CslItem, DocumentNode } from '#lib/features/documents/types.ts';
import type { Change, Fragment } from './api.ts';

const ROOT_ID = 'comparison-root';

export type SourceVersion =
	{ kind: 'citable'; item: CslItem } | { kind: 'redacted' } | { kind: 'unreadable' };

export function toDocumentNode(fragment: Fragment | null): DocumentNode | null {
	return typeof fragment?.type === 'string' ? (fragment as DocumentNode) : null;
}

export function createFragmentDocument(nodes: readonly DocumentNode[]): ArticleDocument {
	const entries = nodes.map((node, index): [string, DocumentNode] => [`fragment-${index}`, node]);
	const root: DocumentNode = { type: 'article', children: entries.map(([id]) => id) };
	return {
		schema: 1,
		root: ROOT_ID,
		nodes: Object.fromEntries([[ROOT_ID, root], ...entries]),
		sources: {}
	};
}

export function listFigures(changes: readonly Change[]): DocumentNode[] {
	return changes
		.flatMap(({ before, after }) => [toDocumentNode(before), toDocumentNode(after)])
		.filter((node): node is DocumentNode => node?.type === 'figure');
}

export function readSource(fragment: Fragment | null): SourceVersion | null {
	if (fragment === null) return null;
	if (fragment.redacted === true) return { kind: 'redacted' };
	const { csl } = fragment;
	if (typeof csl !== 'object' || csl === null || Array.isArray(csl)) return { kind: 'unreadable' };
	return { kind: 'citable', item: csl as CslItem };
}
