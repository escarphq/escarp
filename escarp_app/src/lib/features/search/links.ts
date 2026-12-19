// SPDX-License-Identifier: AGPL-3.0-only

import { resolve } from '$app/paths';

export function readSearchLocation(url: Pick<URL, 'search'>) {
	const parameters = new URLSearchParams(url.search);
	return { query: parameters.get('q')?.trim() ?? '', cursor: parameters.get('cursor') };
}

export function resolveSearchPath(query: string, cursor: string | null = null) {
	const parameters = new URLSearchParams({ q: query });
	if (cursor !== null) parameters.set('cursor', cursor);
	return resolve(`/search?${parameters.toString()}`);
}
