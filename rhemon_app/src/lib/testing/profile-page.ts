// SPDX-License-Identifier: AGPL-3.0-only

import ProfilePage from '../../routes/@[username]/+page.svelte';
import { ACCOUNT_NAME, TEST_AVATAR_COLOR, openPage } from './page-harness.ts';

export async function openOwnProfile(width: number): Promise<void> {
	await openPage(width, ProfilePage, {
		params: { username: ACCOUNT_NAME },
		data: {
			profile: {
				username: ACCOUNT_NAME,
				displayName: 'Ada',
				biography: '',
				avatar: null,
				defaultAvatarColor: TEST_AVATAR_COLOR,
				badges: [],
				registeredAt: '2026-12-01T12:00:00Z'
			},
			content: { status: 'none' },
			media: {}
		}
	});
}
