// SPDX-License-Identifier: AGPL-3.0-only

import { redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import { loadPublicProfile, requireProfile } from '#lib/features/profiles/api.ts';
import type { PageLoadEvent } from './$types';

export async function load({ params, url, fetch }: PageLoadEvent) {
	const profile = requireProfile(await loadPublicProfile(fetch, params.username));
	if (profile.username !== params.username) {
		const path = resolve('/@[username]', { username: profile.username });
		redirect(308, new URL(path, url).pathname);
	}
	return { profile };
}
