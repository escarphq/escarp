// SPDX-License-Identifier: AGPL-3.0-only

import { resolve } from '$app/paths';
import { baseLocale, getLocale } from '#lib/paraglide/runtime.js';
import { POLICIES_CATEGORY, type HelpCategorySlug } from './categories.ts';
import type { HelpEntry } from './types.ts';

export function resolveHelpHomePath() {
	return resolve('/help/[[lang=help_language]]', currentLanguage());
}

export function resolveHelpSearchPath() {
	return resolve('/help/[[lang=help_language]]/search', currentLanguage());
}

export function resolveHelpCategoryPath(category: HelpCategorySlug) {
	return category === POLICIES_CATEGORY
		? resolve('/help/[[lang=help_language]]/policies', currentLanguage())
		: resolve('/help/[[lang=help_language]]/category/[slug]', {
				...currentLanguage(),
				slug: category
			});
}

export function resolveHelpEntryPath({ kind, slug }: Pick<HelpEntry, 'kind' | 'slug'>) {
	return kind === 'policy'
		? resolve('/help/[[lang=help_language]]/policies/[slug]', { ...currentLanguage(), slug })
		: resolve('/help/[[lang=help_language]]/article/[slug]', { ...currentLanguage(), slug });
}

function currentLanguage() {
	const locale = getLocale();
	return locale === baseLocale ? {} : { lang: locale };
}
