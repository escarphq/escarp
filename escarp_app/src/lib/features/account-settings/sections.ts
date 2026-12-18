// SPDX-License-Identifier: AGPL-3.0-only

import type { RouteId } from '$app/types';

export interface SettingsSection {
	label: string;
	route: Extract<RouteId, `/settings/${string}`>;
}

export const SETTINGS_SECTIONS: readonly SettingsSection[] = [
	{ label: 'Profile', route: '/settings/profile' },
	{ label: 'Account', route: '/settings/account' },
	{ label: 'Security', route: '/settings/security' },
	{ label: 'Sessions', route: '/settings/sessions' },
	{ label: 'Badges', route: '/settings/badges' },
	{ label: 'Preferences', route: '/settings/preferences' }
];

export function findSettingsSection(routeId: string | null): SettingsSection | undefined {
	return SETTINGS_SECTIONS.find((section) => section.route === routeId);
}
