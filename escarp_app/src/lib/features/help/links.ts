// SPDX-License-Identifier: AGPL-3.0-only

import { resolve } from '$app/paths';
import { POLICIES_CATEGORY, type HelpCategorySlug } from './categories.ts';
import type { HelpEntry } from './types.ts';

export function resolveHelpCategoryPath(category: HelpCategorySlug) {
	return category === POLICIES_CATEGORY
		? resolve('/help/policies')
		: resolve('/help/category/[slug]', { slug: category });
}

export function resolveHelpEntryPath({ kind, slug }: Pick<HelpEntry, 'kind' | 'slug'>) {
	return kind === 'policy'
		? resolve('/help/policies/[slug]', { slug })
		: resolve('/help/article/[slug]', { slug });
}
