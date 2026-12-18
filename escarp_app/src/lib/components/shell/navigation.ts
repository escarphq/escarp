// SPDX-License-Identifier: AGPL-3.0-only

import type { RouteId } from '$app/types';

type StaticRouteId = Exclude<RouteId, `${string}[${string}`>;

export interface NavigationItem {
	label: string;
	href: StaticRouteId | `${StaticRouteId}#${string}`;
	preloadData: 'hover' | 'false';
}

export const NAVIGATION_ITEMS = [
	{ label: 'Random article', href: '/random', preloadData: 'false' }
] as const satisfies readonly NavigationItem[];

export function isNavigationItemActive(itemPath: string, currentPath: string): boolean {
	if (itemPath.includes('#')) return false;
	if (itemPath === '/') return currentPath === '/';
	return currentPath === itemPath || currentPath.startsWith(`${itemPath}/`);
}
