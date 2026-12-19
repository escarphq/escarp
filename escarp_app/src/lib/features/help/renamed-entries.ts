// SPDX-License-Identifier: AGPL-3.0-only

import { redirect } from '@sveltejs/kit';
import { resolveHelpEntryPath } from './links.ts';
import type { HelpEntry } from './types.ts';

const RENAMED_SLUGS: Record<HelpEntry['kind'], ReadonlyMap<string, string>> = {
	article: new Map([['what-is-escarp', 'what-is-rhemon']]),
	policy: new Map([['what-belongs-on-escarp', 'what-belongs-on-rhemon']])
};

export function redirectRenamedHelpEntry(kind: HelpEntry['kind'], slug: string): void {
	const currentSlug = RENAMED_SLUGS[kind].get(slug);
	if (currentSlug) redirect(308, resolveHelpEntryPath({ kind, slug: currentSlug }));
}
