// SPDX-License-Identifier: AGPL-3.0-only

import { error } from '@sveltejs/kit';
import { isUuid } from '#lib/features/articles/api.ts';
import type { PageLoadEvent } from './$types';

export function load({ params }: PageLoadEvent) {
	if (!isUuid(params.draft)) error(404, 'Draft not found');
	return { draftId: params.draft.toLowerCase() };
}
