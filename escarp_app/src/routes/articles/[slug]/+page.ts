// SPDX-License-Identifier: AGPL-3.0-only

import { error } from '@sveltejs/kit';
import type { PageLoadEvent } from './$types';
import { findArticle } from '#lib/features/articles/catalog.ts';

export async function load({ params }: PageLoadEvent) {
	const summary = await findArticle(params.slug);
	if (!summary) error(404, 'Article not found');
	return { summary };
}
