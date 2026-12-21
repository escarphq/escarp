// SPDX-License-Identifier: AGPL-3.0-only

import { resolve } from '$app/paths';
import { loadChanges } from '#lib/features/changes/load.ts';
import type { PageLoadEvent } from './$types';

export function load({ url, fetch }: PageLoadEvent) {
	return loadChanges({ fetch, url, scope: { kind: 'all' }, basePath: resolve('/changes') });
}
