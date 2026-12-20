// SPDX-License-Identifier: AGPL-3.0-only

import { redirect, type LoadEvent } from '@sveltejs/kit';

export function redirectToCurrentPath(
	{ url, setHeaders }: Pick<LoadEvent, 'url' | 'setHeaders'>,
	currentPath: string,
	search = ''
): void {
	const { pathname } = new URL(currentPath, url);
	if (pathname === url.pathname) return;
	setHeaders({ 'cache-control': 'no-store' });
	redirect(308, `${pathname}${search}`);
}
