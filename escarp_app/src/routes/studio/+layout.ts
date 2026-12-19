// SPDX-License-Identifier: AGPL-3.0-only

import { error } from '@sveltejs/kit';

export const ssr = false;

export function load() {
	if (!import.meta.env.DEV) error(404, 'Not found');
}
