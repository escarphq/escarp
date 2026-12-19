// SPDX-License-Identifier: AGPL-3.0-only

import { error } from '@sveltejs/kit';
import { findHelpDocument } from '#lib/features/help/documents.server.ts';
import { redirectRenamedHelpEntry } from '#lib/features/help/renamed-entries.ts';
import { m } from '#lib/paraglide/messages.js';

import type { PageServerLoadEvent } from './$types';

export async function load({ params }: PageServerLoadEvent) {
	redirectRenamedHelpEntry('article', params.slug);
	const helpDocument = await findHelpDocument('article', params.slug);
	if (!helpDocument) error(404, m.help_not_found_title());
	return { helpDocument };
}
