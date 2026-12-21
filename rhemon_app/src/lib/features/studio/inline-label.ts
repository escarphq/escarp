// SPDX-License-Identifier: AGPL-3.0-only

import { getLocale, type Locale } from '#lib/paraglide/runtime.js';

const LOWERCASED_IN_SENTENCES: ReadonlySet<Locale> = new Set<Locale>(['en']);

export function toInlineLabel(label: string): string {
	const locale = getLocale();
	return LOWERCASED_IN_SENTENCES.has(locale) ? label.toLocaleLowerCase(locale) : label;
}
