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

function describeLanguage(value: string): LanguageOption {
	return { value, label: CONTENT_LANGUAGE_NAMES[value] ?? value };
}

export function listLanguageOptions(current: string): LanguageOption[] {
	const languages = new Set([...CONTENT_LANGUAGES, current]);
	languages.delete(UNDETERMINED_LANGUAGE);
	return [
		{ value: UNDETERMINED_LANGUAGE, label: 'Not specified' },
		...Array.from(languages, describeLanguage).sort((a, b) => a.label.localeCompare(b.label, 'en'))
	];
}
