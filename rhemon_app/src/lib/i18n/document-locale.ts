// SPDX-License-Identifier: AGPL-3.0-only

import { baseLocale, overwriteGetLocale, toLocale } from '#lib/paraglide/runtime.js';

export function adoptDocumentLocale(): void {
	const documentLocale = toLocale(document.documentElement.lang) ?? baseLocale;
	overwriteGetLocale(() => documentLocale);
}
