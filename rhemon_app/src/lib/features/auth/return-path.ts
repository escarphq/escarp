// SPDX-License-Identifier: AGPL-3.0-only

import { resolve } from '$app/paths';

const RETURN_PARAMETER = 'return';
const RETURN_SECTIONS: readonly string[] = [
	'studio',
	'edit',
	'console',
	'articles',
	'watchlist',
	'notifications'
];

interface PageAddress {
	readonly origin: string;
	readonly searchParams: Pick<URLSearchParams, 'get'>;
}

export function resolveSignInPath(returnPath: string): string {
	return `${resolve('/login')}?${new URLSearchParams({ [RETURN_PARAMETER]: returnPath })}`;
}

export function readReturnPath(url: PageAddress): string | null {
	const value = url.searchParams.get(RETURN_PARAMETER);
	if (value === null || !value.startsWith('/')) return null;
	const target = new URL(value, url.origin);
	if (target.origin !== url.origin || !RETURN_SECTIONS.includes(target.pathname.split('/')[1]))
		return null;
	return `${target.pathname}${target.search}${target.hash}`;
}
