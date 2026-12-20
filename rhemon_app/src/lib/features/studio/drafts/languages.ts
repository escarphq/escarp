// SPDX-License-Identifier: AGPL-3.0-only

import { CONTENT_LANGUAGE_NAMES } from '#lib/features/documents/content-language-names.ts';
import {
	CONTENT_LANGUAGES,
	UNDETERMINED_LANGUAGE
} from '#lib/features/documents/content-languages.ts';

export interface LanguageOption {
	value: string;
	label: string;
}

const NOT_SPECIFIED = 'Not specified';

export function describeLanguage(language: string): string {
	if (language === UNDETERMINED_LANGUAGE) return NOT_SPECIFIED;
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
		{ value: UNDETERMINED_LANGUAGE, label: NOT_SPECIFIED },
		...listSpecificLanguages(current)
	];
}
