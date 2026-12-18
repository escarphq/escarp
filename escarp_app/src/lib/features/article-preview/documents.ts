// SPDX-License-Identifier: AGPL-3.0-only

import type { PreviewDocument } from './types.ts';

export async function loadPreviewDocument(slug: string): Promise<PreviewDocument | undefined> {
	if (!import.meta.env.DEV) return undefined;
	const { developmentFixtureDocuments } =
		await import('#lib/fixtures/article-preview-documents.ts');
	return developmentFixtureDocuments[slug];
}
