// SPDX-License-Identifier: AGPL-3.0-only

import { redirect } from '@sveltejs/kit';
import { resolveAccessPath } from '#lib/features/auth/return-path.ts';
import { loadAdmission } from '#lib/features/instance-access/api.ts';
import { isReachableWithoutAdmission } from '#lib/features/instance-access/gate.ts';
import { isPrivate, type AccessState } from '#lib/features/instance-access/instance.ts';
import type { LayoutServerLoadEvent } from './$types';

export async function load({
	locals,
	url,
	route,
	fetch
}: LayoutServerLoadEvent): Promise<Partial<AccessState>> {
	const instance = await locals.instance;
	if (!isPrivate(instance)) return { instance, admission: null };

	const returnPath = `${url.pathname}${url.search}`;
	const admission = await loadAdmission(fetch);
	if (admission !== 'admitted' && !isReachableWithoutAdmission(route.id, admission)) {
		redirect(303, resolveAccessPath(returnPath));
	}
	return { instance, admission };
}
