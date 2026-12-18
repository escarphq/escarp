// SPDX-License-Identifier: AGPL-3.0-only

import { error } from '@sveltejs/kit';
import { findHelpDocument } from '#lib/features/help/documents.server.ts';
import { HELP_MESSAGES } from '#lib/features/help/messages.ts';
import type { PageServerLoadEvent } from './$types';

export async function load({ params }: PageServerLoadEvent) {
	const helpDocument = await findHelpDocument('article', params.slug);
	if (!helpDocument) error(404, HELP_MESSAGES.errors.notFoundTitle);
	return { helpDocument };
}
