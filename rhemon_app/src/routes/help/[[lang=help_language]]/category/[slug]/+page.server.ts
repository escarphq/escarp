// SPDX-License-Identifier: AGPL-3.0-only

import { error, redirect } from '@sveltejs/kit';

import { POLICIES_CATEGORY } from '#lib/features/help/categories.ts';
import { listHelpTopics } from '#lib/features/help/documents.server.ts';
import { resolveHelpCategoryPath } from '#lib/features/help/links.ts';
import { m } from '#lib/paraglide/messages.js';
import type { PageServerLoadEvent } from './$types';

export async function load({ params }: PageServerLoadEvent) {
	if (params.slug === POLICIES_CATEGORY) redirect(308, resolveHelpCategoryPath(POLICIES_CATEGORY));
	const topics = await listHelpTopics();
	const topic = topics.find(({ category }) => category === params.slug);
	if (!topic || topic.entries.length === 0) error(404, m.help_not_found_title());
	return { topic, topics };
}
