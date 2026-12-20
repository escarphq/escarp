// SPDX-License-Identifier: AGPL-3.0-only

import { getTextDirection, locales, type Locale } from '#lib/paraglide/runtime.js';

export interface InterfaceLanguage {
	locale: Locale;
	name: string;
	direction: 'ltr' | 'rtl';
}

export const INTERFACE_LANGUAGES: readonly InterfaceLanguage[] = locales.map((locale) => ({
	locale,
	name: new Intl.DisplayNames(locale, { type: 'language' }).of(locale) ?? locale,
	direction: getTextDirection(locale)
}));
