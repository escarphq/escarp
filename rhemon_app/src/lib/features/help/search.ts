// SPDX-License-Identifier: AGPL-3.0-only

import { toPlainText } from '#lib/features/documents/content.ts';
import { listInlineContents } from '#lib/features/documents/element-contents.ts';
import { buildDocumentTree, listReadingOrder } from '#lib/features/documents/tree.ts';
import type { ArticleDocument, DocumentNode } from '#lib/features/documents/types.ts';
import type { Locale } from '#lib/paraglide/runtime.js';

interface SearchableDocument {
	title: string;
	document: ArticleDocument;
}

interface Relevance {
	titleTerms: number;
	headingTerms: number;
}

const TERM_SEPARATORS = /[^\p{L}\p{N}]+/u;
const COMBINING_MARKS = /\p{M}+/gu;

export function findMatchingDocuments<T extends SearchableDocument>(
	documents: readonly T[],
	query: string,
	locale: Locale
): T[] {
	const terms = normalizeSearchText(query).split(TERM_SEPARATORS).filter(Boolean);
	if (terms.length === 0) return [];
	return documents
		.flatMap((document) => {
			const relevance = rateRelevance(document, terms);
			return relevance ? [{ document, relevance }] : [];
		})
		.sort(
			(first, second) =>
				second.relevance.titleTerms - first.relevance.titleTerms ||
				second.relevance.headingTerms - first.relevance.headingTerms ||
				first.document.title.localeCompare(second.document.title, locale)
		)
		.map(({ document }) => document);
}

function rateRelevance(
	{ title, document }: SearchableDocument,
	terms: readonly string[]
): Relevance | null {
	const titleText = normalizeSearchText(title);
	const headingText = normalizeSearchText(extractText(document, isHeading));
	const fullText = normalizeSearchText(extractText(document));
	if (!terms.every((term) => fullText.includes(term))) return null;
	const termsOutsideTitle = terms.filter((term) => !titleText.includes(term));
	return {
		titleTerms: terms.length - termsOutsideTitle.length,
		headingTerms: termsOutsideTitle.filter((term) => headingText.includes(term)).length
	};
}

function normalizeSearchText(text: string): string {
	return text.normalize('NFKD').replace(COMBINING_MARKS, '').toLowerCase().replaceAll('ß', 'ss');
}

function isHeading({ type }: DocumentNode): boolean {
	return type === 'heading';
}

function extractText(
	document: ArticleDocument,
	includesNode: (node: DocumentNode) => boolean = () => true
): string {
	return listReadingOrder(document, buildDocumentTree(document))
		.map((id) => document.nodes[id])
		.filter(includesNode)
		.flatMap(listInlineContents)
		.map(toPlainText)
		.join('\n');
}
