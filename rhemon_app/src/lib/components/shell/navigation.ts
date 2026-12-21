// SPDX-License-Identifier: AGPL-3.0-only

import type { LucideProps } from '@lucide/svelte';
import History from '@lucide/svelte/icons/history';
import Shuffle from '@lucide/svelte/icons/shuffle';
import type { Component } from 'svelte';
import type { RouteId } from '$app/types';
import { m } from '#lib/paraglide/messages.js';

type StaticRouteId = Exclude<RouteId, `${string}[${string}`>;

export interface NavigationItem {
	besideSearch: boolean;
	label: () => string;
	href: StaticRouteId | `${StaticRouteId}#${string}`;
	icon: Component<LucideProps>;
	preloadData: 'hover' | 'false';
}

export const NAVIGATION_ITEMS = [
	{
		label: m.navigation_random_article,
		href: '/random',
		icon: Shuffle,
		preloadData: 'false',
		besideSearch: true
	},
	{
		label: m.navigation_recent_changes,
		href: '/changes',
		icon: History,
		preloadData: 'hover',
		besideSearch: false
	}
] as const satisfies readonly NavigationItem[];

export function isNavigationItemActive(itemPath: string, currentPath: string): boolean {
	if (itemPath.includes('#')) return false;
	if (itemPath === '/') return currentPath === '/';
	return currentPath === itemPath || currentPath.startsWith(`${itemPath}/`);
}
