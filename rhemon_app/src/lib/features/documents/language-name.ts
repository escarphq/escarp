// SPDX-License-Identifier: AGPL-3.0-only

import { localizedLanguageNames } from '#lib/i18n/formatting.ts';
import { m } from '#lib/paraglide/messages.js';
import { baseLocale, getLocale } from '#lib/paraglide/runtime.js';
import { CONTENT_LANGUAGE_NAMES } from './content-language-names.ts';

const languageNames = localizedLanguageNames({ fallback: 'none' });

export function formatLanguageName(language: string): string {
	if (!language) return m.language_not_specified();
	return findLocalizedName(language) ?? CONTENT_LANGUAGE_NAMES[language] ?? language;
}

function findLocalizedName(language: string): string | undefined {
	const isRenamedByIntl = new Intl.Locale(language).toString() !== language;
	if (getLocale() === baseLocale || isRenamedByIntl) return undefined;
	return languageNames().of(language);
}
