// SPDX-License-Identifier: AGPL-3.0-only

import { listInlineContents, toPlainText } from '#lib/features/documents/content.ts';
import { buildDocumentTree, listReadingOrder } from '#lib/features/documents/tree.ts';
import type { ArticleDocument } from '#lib/features/documents/types.ts';

interface SearchableDocument {
	title: string;
	document: ArticleDocument;
}

const TERM_SEPARATORS = /[^\p{L}\p{N}]+/u;
const COMBINING_MARKS = /\p{M}+/gu;

export function findMatchingDocuments<T extends SearchableDocument>(
	documents: readonly T[],
	query: string
): T[] {
	const terms = normalizeSearchText(query).split(TERM_SEPARATORS).filter(Boolean);
	if (terms.length === 0) return [];
	return documents
		.filter(({ document }) => {
			const text = normalizeSearchText(extractText(document));
			return terms.every((term) => text.includes(term));
		})
		.map((document) => ({ document, titleMatches: countTitleMatches(document.title, terms) }))
		.sort((first, second) => second.titleMatches - first.titleMatches)
		.map(({ document }) => document);
}

function normalizeSearchText(text: string): string {
	return text.normalize('NFKD').replace(COMBINING_MARKS, '').toLowerCase();
}

function extractText(document: ArticleDocument): string {
	const tree = buildDocumentTree(document);
	return listReadingOrder(document, tree)
		.flatMap((id) => listInlineContents(document.nodes[id]))
		.map(toPlainText)
		.join('\n');
}

function countTitleMatches(title: string, terms: readonly string[]): number {
	const normalizedTitle = normalizeSearchText(title);
	return terms.filter((term) => normalizedTitle.includes(term)).length;
}
