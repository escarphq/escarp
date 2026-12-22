// SPDX-License-Identifier: AGPL-3.0-only

import type { RouteId } from '$app/types';
import type { Admission } from './instance.ts';

const OPEN_ROUTES: readonly string[] = [
	'/access',
	'/invite',
	'/login',
	'/register',
	'/verify-email',
	'/forgot-password',
	'/reset-password',
	'/report',
	'/help'
];

const WAITING_ROUTES: readonly string[] = [
	'/settings/account',
	'/settings/preferences',
	'/settings/security',
	'/settings/sessions'
];

function isWithin(routeId: string, parent: string): boolean {
	return routeId === parent || routeId.startsWith(`${parent}/`);
}

export function isReachableWithoutAdmission(
	routeId: RouteId | null,
	admission: Admission
): boolean {
	if (routeId === null) return true;
	if (OPEN_ROUTES.some((route) => isWithin(routeId, route))) return true;
	return admission === 'waiting' && WAITING_ROUTES.some((route) => isWithin(routeId, route));
}
