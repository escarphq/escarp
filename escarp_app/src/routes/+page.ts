// SPDX-License-Identifier: AGPL-3.0-only

import { loadHomepage } from '#lib/features/articles/catalog.ts';

export async function load() {
	return loadHomepage();
}
