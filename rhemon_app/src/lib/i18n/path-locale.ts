// SPDX-License-Identifier: AGPL-3.0-only

import { baseLocale, isLocale, type Locale } from '#lib/paraglide/runtime.js';

const HELP_AREA = 'help';
const STUDIO_AREA = 'studio';

export function findPathLocale(pathname: string): Locale | undefined {
	const [, area, segment] = pathname.split('/');
	if (area === STUDIO_AREA) return baseLocale;
	if (area !== HELP_AREA) return undefined;
	return isLocale(segment) ? segment : baseLocale;
}

export function localizePathname(pathname: string, locale: Locale): string {
	const [, area, segment, ...rest] = pathname.split('/');
	if (area !== HELP_AREA) return pathname;
	const language = locale === baseLocale ? [] : [locale];
	const pages = segment === undefined || isLocale(segment) ? rest : [segment, ...rest];
	return ['', HELP_AREA, ...language, ...pages].join('/');
}
