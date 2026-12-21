// SPDX-License-Identifier: AGPL-3.0-only

import {
	CONTENT_LANGUAGES,
	UNDETERMINED_LANGUAGE
} from '#lib/features/documents/content-languages.ts';
import { formatLanguageName } from '#lib/features/documents/language-name.ts';
import { m } from '#lib/paraglide/messages.js';
import { getLocale } from '#lib/paraglide/runtime.js';

export interface FilterOption {
	value: string;
	label: string;
}

export function listLanguageFilterOptions(): FilterOption[] {
	const locale = getLocale();
	const languages = CONTENT_LANGUAGES.filter((language) => language !== UNDETERMINED_LANGUAGE)
		.map((value) => ({ value, label: formatLanguageName(value) }))
		.sort((a, b) => a.label.localeCompare(b.label, locale));
	return [{ value: '', label: m.changes_filter_all_languages() }, ...languages];
}
