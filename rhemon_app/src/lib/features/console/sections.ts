// SPDX-License-Identifier: AGPL-3.0-only

import type { RouteId } from '$app/types';
import { m } from '#lib/paraglide/messages.js';

export interface ConsoleSection {
	label: () => string;
	description: () => string;
	route: Exclude<Extract<RouteId, `/console/${string}`>, `${string}[${string}`>;
	permissions: readonly string[];
}

export const CONSOLE_SECTIONS: readonly ConsoleSection[] = [
	{
		label: m.console_reports_title,
		description: m.console_reports_description,
		route: '/console/reports',
		permissions: ['reports.manage']
	},
	{
		label: m.console_redactions_title,
		description: m.console_redactions_description,
		route: '/console/redactions',
		permissions: ['content.redact', 'audit_log.read']
	},
	{
		label: m.console_audit_title,
		description: m.console_audit_description,
		route: '/console/audit-log',
		permissions: ['audit_log.read']
	}
];

export function isSectionAvailable(
	section: ConsoleSection,
	permissions: ReadonlySet<string>
): boolean {
	return section.permissions.some((permission) => permissions.has(permission));
}

export function findConsoleSection(routeId: string | null): ConsoleSection | undefined {
	return CONSOLE_SECTIONS.find(
		({ route }) => routeId === route || routeId?.startsWith(`${route}/`)
	);
}
