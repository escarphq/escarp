// SPDX-License-Identifier: AGPL-3.0-only

import type { ArticleDocument, NodeId } from '#lib/features/documents/types.ts';
import { DOCUMENT_SCHEMA_VERSION } from '#lib/features/documents/schema.ts';

const CANVAS = { width: 1200, height: 800 } as const;
const TITLE_FRAME = { x: 64, y: 64, width: 720, height: 72, z: 0 } as const;

export type DocumentType = 'article' | 'profile';

export function createNewDocument(createId: () => NodeId, type: DocumentType): ArticleDocument {
	const root = createId();
	const heading = createId();
	return {
		schema: DOCUMENT_SCHEMA_VERSION,
		root,
		nodes: {
			[root]: {
				type,
				children: [heading],
				layouts: { wide: { mode: 'free', ...CANVAS } }
			},
			[heading]: { type: 'heading', content: [], frames: { wide: { ...TITLE_FRAME } } }
		},
		sources: {}
	};
}
