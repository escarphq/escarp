// SPDX-License-Identifier: AGPL-3.0-only

import type { RouteId } from '$app/types';
import { m } from '#lib/paraglide/messages.js';

export interface SettingsSection {
	label: () => string;
	route: Extract<RouteId, `/settings/${string}`>;
}

export const SETTINGS_SECTIONS: readonly SettingsSection[] = [
	{ label: m.settings_profile_title, route: '/settings/profile' },
	{ label: m.settings_account_title, route: '/settings/account' },
	{ label: m.settings_security_title, route: '/settings/security' },
	{ label: m.settings_sessions_title, route: '/settings/sessions' },
	{ label: m.settings_badges_title, route: '/settings/badges' },
	{ label: m.settings_preferences_title, route: '/settings/preferences' }
];

export function findSettingsSection(routeId: string | null): SettingsSection | undefined {
	return SETTINGS_SECTIONS.find((section) => section.route === routeId);
}
