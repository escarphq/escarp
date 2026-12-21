// SPDX-License-Identifier: AGPL-3.0-only

import { error } from '@sveltejs/kit';
import { RHEMON_STUDIO_ENABLED } from '$app/env/public';

export const ssr = false;

export function load() {
	if (!RHEMON_STUDIO_ENABLED) error(404, 'Not found');
}
