// SPDX-License-Identifier: AGPL-3.0-only

import { error } from '@sveltejs/kit';
import { isUuid } from '#lib/features/articles/api.ts';
import type { PageLoadEvent } from './$types';

export function load({ params, url }: PageLoadEvent) {
	if (!isUuid(params.article)) error(404, 'Article not found');
	return {
		articleId: params.article,
		language: url.searchParams.get('language') ?? undefined
	};
}
