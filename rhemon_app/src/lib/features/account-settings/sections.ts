// SPDX-License-Identifier: AGPL-3.0-only

import type { RouteId } from '$app/types';
import { m } from '#lib/paraglide/messages.js';

type SettingsRoute = Exclude<Extract<RouteId, `/settings/${string}`>, `${string}[${string}`>;

export interface SettingsSection {
	label: () => string;
	route: SettingsRoute;
}

export const SETTINGS_SECTIONS: readonly SettingsSection[] = [
	{ label: m.settings_profile_title, route: '/settings/profile' },
	{ label: m.settings_account_title, route: '/settings/account' },
	{ label: m.settings_security_title, route: '/settings/security' },
	{ label: m.settings_sessions_title, route: '/settings/sessions' },
	{ label: m.settings_badges_title, route: '/settings/badges' },
	{ label: m.settings_preferences_title, route: '/settings/preferences' },
	{ label: m.settings_developer_title, route: '/settings/developer' }
];

export function findSettingsSection(routeId: string | null): SettingsSection | undefined {
	return SETTINGS_SECTIONS.find(
		(section) => section.route === routeId || routeId?.startsWith(`${section.route}/`)
	);
}
