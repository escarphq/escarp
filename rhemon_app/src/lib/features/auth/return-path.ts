// SPDX-License-Identifier: AGPL-3.0-only

import { resolve } from '$app/paths';
import { isStudioPath } from '#lib/features/studio/studio-route.ts';

const RETURN_PARAMETER = 'return';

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
	if (target.origin !== url.origin || !isStudioPath(target.pathname)) return null;
	return `${target.pathname}${target.search}${target.hash}`;
}
