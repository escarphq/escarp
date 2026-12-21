// SPDX-License-Identifier: AGPL-3.0-only

import { redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import { loadChanges } from '#lib/features/changes/load.ts';
import { loadPublicProfile, requireProfile } from '#lib/features/profiles/api.ts';
import type { PageLoadEvent } from './$types';

export async function load({ params, url, fetch }: PageLoadEvent) {
	const { username } = params;
	const [profileOutcome, changes] = await Promise.all([
		loadPublicProfile(fetch, username),
		loadChanges({
			fetch,
			url,
			scope: { kind: 'account', username },
			basePath: resolve('/@[username]/contributions', { username })
		})
	]);
	const profile = requireProfile(profileOutcome);
	if (profile.username !== username) {
		const path = resolve('/@[username]/contributions', { username: profile.username });
		redirect(308, `${path}${url.search}`);
	}
	return { profile, ...changes };
}
