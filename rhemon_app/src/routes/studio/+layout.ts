// SPDX-License-Identifier: AGPL-3.0-only

import { error } from '@sveltejs/kit';
import { isStudioAvailable } from '#lib/features/studio/availability.ts';

export const ssr = false;

export function load() {
	if (!isStudioAvailable()) error(404, 'Not found');
}
