// SPDX-License-Identifier: AGPL-3.0-only

import type { RouteId } from '$app/types';

export type Area =
	'encyclopedia' | 'help' | 'account' | 'settings' | 'editor' | 'studio' | 'general';

const AREA_ROUTES: readonly (readonly [Area, readonly string[]])[] = [
	['studio', ['/studio']],
	['editor', ['/edit/[article]', '/edit/drafts', '/edit/translate']],
	['help', ['/help']],
	[
		'account',
		[
			'/access',
			'/invite',
			'/login',
			'/register',
			'/forgot-password',
			'/reset-password',
			'/verify-email'
		]
	],
	['settings', ['/settings']],
	[
		'encyclopedia',
		[
			'/articles',
			'/changes',
			'/edit',
			'/notifications',
			'/random',
			'/report',
			'/search',
			'/watchlist',
			'/@[username]'
		]
	]
];

const UNMATCHED_HELP_PATHS: readonly string[] = ['/help'];

const DESIGNED_AREAS: ReadonlySet<Area> = new Set<Area>([
	'encyclopedia',
	'help',
	'account',
	'settings'
]);

const RAIL_ROUTES: ReadonlySet<RouteId | null> = new Set<RouteId>([
	'/',
	'/articles',
	'/changes',
	'/edit',
	'/notifications',
	'/random',
	'/search',
	'/watchlist'
]);

function isWithin(routeId: string, parent: string): boolean {
	return routeId === parent || routeId.startsWith(`${parent}/`);
}

export function resolveArea(routeId: RouteId | null, hasError: boolean, pathname = ''): Area {
	if (routeId === null) {
		return UNMATCHED_HELP_PATHS.some((path) => isWithin(pathname, path)) ? 'help' : 'encyclopedia';
	}
	if (routeId === '/') return 'encyclopedia';
	const area =
		AREA_ROUTES.find(([, routes]) => routes.some((route) => isWithin(routeId, route)))?.[0] ??
		'general';
	if (!hasError) return area;
	return area === 'editor' ? 'encyclopedia' : area === 'studio' ? 'general' : area;
}

export function usesSiteShell(area: Area): boolean {
	return DESIGNED_AREAS.has(area);
}

export function showsNavigationRail(
	routeId: RouteId | null,
	hasError: boolean,
	area: Area = 'encyclopedia'
): boolean {
	if (area !== 'encyclopedia') return false;
	return hasError || RAIL_ROUTES.has(routeId);
}
