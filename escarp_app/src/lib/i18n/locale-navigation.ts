// SPDX-License-Identifier: AGPL-3.0-only

import type { OnNavigate } from '$app/navigation';
import {
	baseLocale,
	extractLocaleFromCookie,
	extractLocaleFromNavigator,
	getLocale,
	setLocale,
	type Locale
} from '#lib/paraglide/runtime.js';
import { findPathLocale, localizePathname } from './path-locale.ts';

export function loadPageInOtherLocale({ from, to, type }: OnNavigate): Promise<never> | undefined {
	if (to === null || !changesLocale(from?.url.pathname, to.url.pathname)) return undefined;
	if (type === 'popstate' || to.url.hash !== '') {
		window.location.reload();
	} else {
		window.location.replace(to.url.href);
	}
	return new Promise<never>(() => undefined);
}

export function reloadRestoredPage(event: Pick<PageTransitionEvent, 'persisted'>): void {
	if (!event.persisted) return;
	const locale = findPathLocale(window.location.pathname) ?? extractLocaleFromCookie();
	if (locale !== undefined && locale !== getLocale()) window.location.reload();
}

export async function chooseLocale(locale: Locale): Promise<void> {
	await setLocale(locale, { reload: false });
	if (locale === getLocale()) return;
	const { pathname, search } = window.location;
	const localizedPathname = localizePathname(pathname, locale);
	if (localizedPathname === pathname) {
		window.location.reload();
	} else {
		window.location.assign(localizedPathname + search);
	}
}

function changesLocale(currentPathname: string | undefined, targetPathname: string): boolean {
	const targetLocale = findPathLocale(targetPathname);
	if (targetLocale !== undefined) return targetLocale !== getLocale();
	if (currentPathname === undefined || findPathLocale(currentPathname) === undefined) return false;
	return findPreferredLocale() !== getLocale();
}

function findPreferredLocale(): Locale {
	return extractLocaleFromCookie() ?? extractLocaleFromNavigator() ?? baseLocale;
}
