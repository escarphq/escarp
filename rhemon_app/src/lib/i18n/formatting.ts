// SPDX-License-Identifier: AGPL-3.0-only

import { getLocale } from '#lib/paraglide/runtime.js';

export function localizedDateTimeFormat(
	options: Intl.DateTimeFormatOptions
): () => Intl.DateTimeFormat {
	return cachePerLocale((locale) => new Intl.DateTimeFormat(locale, options));
}

export function localizedNumberFormat(options?: Intl.NumberFormatOptions): () => Intl.NumberFormat {
	return cachePerLocale((locale) => new Intl.NumberFormat(locale, options));
}

export function localizedListFormat(options?: Intl.ListFormatOptions): () => Intl.ListFormat {
	return cachePerLocale((locale) => new Intl.ListFormat(locale, options));
}

export function localizedLanguageNames(
	options: Omit<Intl.DisplayNamesOptions, 'type'>
): () => Intl.DisplayNames {
	return cachePerLocale(
		(locale) => new Intl.DisplayNames(locale, { ...options, type: 'language' })
	);
}

function cachePerLocale<Format>(createFormat: (locale: string) => Format): () => Format {
	const formats = new Map<string, Format>();
	return () => {
		const locale = getLocale();
		const cached = formats.get(locale);
		if (cached !== undefined) return cached;
		const format = createFormat(locale);
		formats.set(locale, format);
		return format;
	};
}
