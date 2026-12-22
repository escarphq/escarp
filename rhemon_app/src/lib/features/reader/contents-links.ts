// SPDX-License-Identifier: AGPL-3.0-only

import { numberCitedSources } from '#lib/features/documents/citations.ts';
import { listContents } from '#lib/features/documents/headings.ts';
import { listReadingOrder, type DocumentTree } from '#lib/features/documents/tree.ts';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import { m } from '#lib/paraglide/messages.js';
import { getLocale } from '#lib/paraglide/runtime.js';

const REFERENCES_ID = 'references';

export interface ContentsLink {
	id: string;
	title: string;
	language?: string;
}

export function listContentsLinks(
	document: ArticleDocument,
	tree: DocumentTree,
	language?: string
): ContentsLink[] {
	const headings = listContents(document, tree).map(({ headingId, title, removed }) => ({
		id: headingId,
		title: removed ? m.reader_heading_removed() : title,
		language: removed ? getLocale() : language
	}));
	const cited = numberCitedSources(document, listReadingOrder(document, tree));
	return cited.size === 0
		? headings
		: [...headings, { id: REFERENCES_ID, title: m.reader_references() }];
}
