// SPDX-License-Identifier: AGPL-3.0-only

import { redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import { readReturnPath } from '#lib/features/auth/return-path.ts';
import { isPrivate } from '#lib/features/instance-access/instance.ts';
import type { PageLoadEvent } from './$types';

export async function load({ parent, url }: PageLoadEvent) {
	const { instance, admission } = await parent();
	if (!isPrivate(instance)) redirect(307, resolve('/'));
	if (admission === 'admitted') redirect(303, readReturnPath(url) ?? resolve('/'));
}
