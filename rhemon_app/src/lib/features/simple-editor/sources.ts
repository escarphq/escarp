// SPDX-License-Identifier: AGPL-3.0-only

import { numberCitedSources } from '#lib/features/documents/citations.ts';
import { buildDocumentTree, listReadingOrder } from '#lib/features/documents/tree.ts';
import type { ArticleDocument, SourceId } from '#lib/features/documents/types.ts';

export function numberSources(document: ArticleDocument): Map<SourceId, number> {
	return numberCitedSources(document, listReadingOrder(document, buildDocumentTree(document)));
}
