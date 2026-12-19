// SPDX-License-Identifier: AGPL-3.0-only

import { redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import { isUuid } from '#lib/features/articles/api.ts';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import type { PageLoadEvent } from './$types';

export function load({ url }: PageLoadEvent) {
	const id = url.searchParams.get('id');
	if (id === null || !isUuid(id)) {
		redirect(307, `${resolve('/studio/drafts/new')}?id=${generateUuidV7()}`);
	}
	return { id };
}
