// SPDX-License-Identifier: AGPL-3.0-only

export const NAVIGATION_RAIL_STORAGE_KEY = 'rhemon-navigation-rail';

const HIDDEN = 'hidden';

export function readNavigationRailOpen(): boolean {
	return document.documentElement.dataset.navigationRail !== HIDDEN;
}

export function persistNavigationRailOpen(open: boolean): void {
	document.documentElement.dataset.navigationRail = open ? 'shown' : HIDDEN;
	try {
		if (open) {
			localStorage.removeItem(NAVIGATION_RAIL_STORAGE_KEY);
		} else {
			localStorage.setItem(NAVIGATION_RAIL_STORAGE_KEY, HIDDEN);
		}
	} catch (error) {
		console.warn('Navigation preference could not be stored.', error);
	}
}
