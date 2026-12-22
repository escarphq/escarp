// SPDX-License-Identifier: AGPL-3.0-only

import { listHelpTopics, searchHelp } from '#lib/features/help/documents.server.ts';
import type { PageServerLoadEvent } from './$types';

export async function load({ url }: PageServerLoadEvent) {
	const query = url.searchParams.get('q')?.trim() ?? '';
	const [results, topics] = await Promise.all([searchHelp(query), listHelpTopics()]);
	return { query, results, topics };
}
