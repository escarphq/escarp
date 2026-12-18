// SPDX-License-Identifier: AGPL-3.0-only

import { POLICIES_CATEGORY } from '#lib/features/help/categories.ts';
import { listHelpTopics } from '#lib/features/help/documents.server.ts';

export async function load() {
	const topics = await listHelpTopics();
	const policies = topics.find(({ category }) => category === POLICIES_CATEGORY);
	return { topic: policies ?? { category: POLICIES_CATEGORY, entries: [] }, topics };
}
