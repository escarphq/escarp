// SPDX-License-Identifier: AGPL-3.0-only

import { error, redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import { POLICIES_CATEGORY } from '#lib/features/help/categories.ts';
import { listHelpTopics } from '#lib/features/help/documents.server.ts';
import { HELP_MESSAGES } from '#lib/features/help/messages.ts';
import type { PageServerLoadEvent } from './$types';

export async function load({ params }: PageServerLoadEvent) {
	if (params.slug === POLICIES_CATEGORY) redirect(308, resolve('/help/policies'));
	const topics = await listHelpTopics();
	const topic = topics.find(({ category }) => category === params.slug);
	if (!topic || topic.entries.length === 0) error(404, HELP_MESSAGES.errors.notFoundTitle);
	return { topic, topics };
}
