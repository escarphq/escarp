// SPDX-License-Identifier: AGPL-3.0-only

import type { ArticleDocument } from './types.ts';

export const DOCUMENT_SCHEMA_VERSION = 1;

export function isSupportedSchema(document: ArticleDocument): boolean {
	return document.schema === DOCUMENT_SCHEMA_VERSION;
}
