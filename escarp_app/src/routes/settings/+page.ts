// SPDX-License-Identifier: AGPL-3.0-only

import { redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';

export function load() {
	redirect(307, resolve('/settings/profile'));
}
