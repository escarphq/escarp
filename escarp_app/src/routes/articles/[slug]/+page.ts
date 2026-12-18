// SPDX-License-Identifier: AGPL-3.0-only

import { error } from '@sveltejs/kit';
import type { PageLoadEvent } from './$types';
import { loadPreviewDocument } from '#lib/features/article-preview/documents.ts';
import { findArticle } from '#lib/features/articles/catalog.ts';

export async function load({ params }: PageLoadEvent) {
	const [summary, previewDocument] = await Promise.all([
		findArticle(params.slug),
		loadPreviewDocument(params.slug)
	]);
	if (!summary) error(404, 'Article not found');
	return { summary, previewDocument };
}
