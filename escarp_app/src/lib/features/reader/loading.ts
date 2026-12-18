// SPDX-License-Identifier: AGPL-3.0-only

import type { ArticleDocument, AssetId } from '#lib/features/documents/types.ts';
import type { ResolvedMedia } from './media.ts';

export interface LoadedArticleDocument {
	document: ArticleDocument;
	media: Record<AssetId, ResolvedMedia>;
}

export async function loadArticleDocument(
	slug: string
): Promise<LoadedArticleDocument | undefined> {
	if (!import.meta.env.DEV) return undefined;
	const { developmentFixtureDocuments } = await import('#lib/fixtures/documents.ts');
	return developmentFixtureDocuments[slug];
}
