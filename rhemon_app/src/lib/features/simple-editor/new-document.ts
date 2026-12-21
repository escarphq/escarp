// SPDX-License-Identifier: AGPL-3.0-only

import { DOCUMENT_SCHEMA_VERSION } from '#lib/features/documents/schema.ts';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import { createTextNode, type CreateId } from './insertion.ts';

export function createFlowDocument(createId: CreateId): ArticleDocument {
	const root = createId();
	const title = createId();
	const text = createId();
	return {
		schema: DOCUMENT_SCHEMA_VERSION,
		root,
		nodes: {
			[root]: { type: 'article', children: [title, text] },
			[title]: { type: 'heading', content: [] },
			[text]: createTextNode(createId)
		},
		sources: {}
	};
}
