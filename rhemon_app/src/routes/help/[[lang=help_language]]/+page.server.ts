// SPDX-License-Identifier: AGPL-3.0-only

import { listHelpTopics } from '#lib/features/help/documents.server.ts';

export async function load() {
	return { topics: await listHelpTopics() };
}
