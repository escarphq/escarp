// SPDX-License-Identifier: AGPL-3.0-only

import { redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import { resolveDocumentMedia } from '#lib/features/media/document-media.ts';
import {
	loadPublicProfile,
	loadPublicProfileDocument,
	requireProfile
} from '#lib/features/profiles/api.ts';
import type { PageLoadEvent } from './$types';

export async function load({ params, url, fetch }: PageLoadEvent) {
	const [profileOutcome, content] = await Promise.all([
		loadPublicProfile(fetch, params.username),
		loadPublicProfileDocument(fetch, params.username)
	]);
	const profile = requireProfile(profileOutcome);
	if (profile.username !== params.username) {
		const path = resolve('/@[username]', { username: profile.username });
		redirect(308, new URL(path, url).pathname);
	}
	const media =
		content.status === 'published' ? await resolveDocumentMedia(fetch, content.document) : {};
	return { profile, content, media };
}
