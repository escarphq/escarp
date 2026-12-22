// SPDX-License-Identifier: AGPL-3.0-only

import { resolve } from '$app/paths';

const RETURN_PARAMETER = 'return';
const HOME_PATH = '/';
const RETURN_SECTIONS: readonly string[] = [
	'studio',
	'edit',
	'console',
	'articles',
	'changes',
	'help',
	'random',
	'search',
	'watchlist',
	'notifications'
];
const PROFILE_PREFIX = '@';

interface PageAddress {
	readonly origin: string;
	readonly searchParams: Pick<URLSearchParams, 'get'>;
}

export function resolveSignInPath(returnPath: string): string {
	return `${resolve('/login')}?${new URLSearchParams({ [RETURN_PARAMETER]: returnPath })}`;
}

export function resolveAccessPath(returnPath: string): string {
	return `${resolve('/access')}?${new URLSearchParams({ [RETURN_PARAMETER]: returnPath })}`;
}

function isReturnPath(pathname: string): boolean {
	if (pathname === HOME_PATH) return true;
	const section = pathname.split('/')[1];
	return RETURN_SECTIONS.includes(section) || section.startsWith(PROFILE_PREFIX);
}

export function readReturnPath(url: PageAddress): string | null {
	const value = url.searchParams.get(RETURN_PARAMETER);
	if (value === null || !value.startsWith('/')) return null;
	const target = new URL(value, url.origin);
	if (target.origin !== url.origin || !isReturnPath(target.pathname)) return null;
	return `${target.pathname}${target.search}${target.hash}`;
}
