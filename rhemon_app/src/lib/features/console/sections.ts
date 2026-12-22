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
		label: m.console_accounts_title,
		description: m.console_accounts_description,
		route: '/console/accounts',
		permissions: ['accounts.admit', 'accounts.restrict', 'roles.assign']
	},
	{
		label: m.console_invitations_title,
		description: m.console_invitations_description,
		route: '/console/invitations',
		permissions: ['invitations.manage']
	},
	{
		label: m.console_admissions_title,
		description: m.console_admissions_description,
		route: '/console/admissions',
		permissions: ['accounts.admit']
	},
	{
		label: m.console_access_title,
		description: m.console_access_description,
		route: '/console/access',
		permissions: ['instance.configure']
	},
	{
		label: m.console_comments_title,
		description: m.console_comments_description,
		route: '/console/comments',
		permissions: ['discussions.moderate']
	},
	{
		label: m.console_media_title,
		description: m.console_media_description,
		route: '/console/media',
		permissions: ['media.remove']
	},
	{
		label: m.console_bots_title,
		description: m.console_bots_description,
		route: '/console/bots',
		permissions: ['bots.manage']
	},
	{
		label: m.console_protection_title,
		description: m.console_protection_description,
		route: '/console/protection',
		permissions: ['articles.protect']
	},
	{
		label: m.console_roles_title,
		description: m.console_roles_description,
		route: '/console/roles',
		permissions: ['roles.assign', 'roles.manage']
	},
	{
		label: m.console_redactions_title,
		description: m.console_redactions_description,
		route: '/console/redactions',
		permissions: ['content.redact', 'audit_log.read']
	},
	{
		label: m.console_system_title,
		description: m.console_system_description,
		route: '/console/system',
		permissions: ['system.view']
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
