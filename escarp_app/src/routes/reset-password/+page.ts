// SPDX-License-Identifier: AGPL-3.0-only

import type { PageLoadEvent } from './$types';

export function load({ setHeaders }: PageLoadEvent) {
	setHeaders({ 'cache-control': 'no-store' });
}
