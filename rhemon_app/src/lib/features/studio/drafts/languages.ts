// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import { CONTENT_LANGUAGE_NAMES } from '#lib/features/documents/content-language-names.ts';
import {
	CONTENT_LANGUAGES,
	UNDETERMINED_LANGUAGE
} from '#lib/features/documents/content-languages.ts';

export interface LanguageOption {
	value: string;
	label: string;
}

export function describeLanguage(language: string): string {
	if (language === UNDETERMINED_LANGUAGE) return m.studio_language_not_specified();
	return CONTENT_LANGUAGE_NAMES[language] ?? language;
}

export function listSpecificLanguages(current: string): LanguageOption[] {
	const languages = new Set([...CONTENT_LANGUAGES, current]);
	languages.delete(UNDETERMINED_LANGUAGE);
	return Array.from(languages, (value) => ({ value, label: describeLanguage(value) })).sort(
		(a, b) => a.label.localeCompare(b.label, 'en')
	);
}

export function listLanguageOptions(current: string): LanguageOption[] {
	return [
		{ value: UNDETERMINED_LANGUAGE, label: m.studio_language_not_specified() },
		...listSpecificLanguages(current)
	];
}
