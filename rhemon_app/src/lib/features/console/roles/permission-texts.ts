// SPDX-License-Identifier: AGPL-3.0-only

import { localizedListFormat } from '#lib/i18n/formatting.ts';
import { m } from '#lib/paraglide/messages.js';
import type { CatalogPermission } from './api.ts';

interface PermissionText {
	label: () => string;
	description: () => string;
}

export interface PermissionDescription {
	label: string;
	description: string;
	translated: boolean;
}

const PERMISSION_TEXTS: ReadonlyMap<string, PermissionText> = new Map([
	[
		'accounts.restrict',
		{
			label: m.console_permission_accounts_restrict,
			description: m.console_permission_accounts_restrict_text
		}
	],
	[
		'articles.edit_protected',
		{
			label: m.console_permission_articles_edit_protected,
			description: m.console_permission_articles_edit_protected_text
		}
	],
	[
		'articles.protect',
		{
			label: m.console_permission_articles_protect,
			description: m.console_permission_articles_protect_text
		}
	],
	[
		'audit_log.read',
		{
			label: m.console_permission_audit_log_read,
			description: m.console_permission_audit_log_read_text
		}
	],
	[
		'content.redact',
		{
			label: m.console_permission_content_redact,
			description: m.console_permission_content_redact_text
		}
	],
	[
		'discussions.moderate',
		{
			label: m.console_permission_discussions_moderate,
			description: m.console_permission_discussions_moderate_text
		}
	],
	[
		'media.remove',
		{
			label: m.console_permission_media_remove,
			description: m.console_permission_media_remove_text
		}
	],
	[
		'reports.manage',
		{
			label: m.console_permission_reports_manage,
			description: m.console_permission_reports_manage_text
		}
	],
	[
		'roles.assign',
		{
			label: m.console_permission_roles_assign,
			description: m.console_permission_roles_assign_text
		}
	],
	[
		'roles.manage',
		{
			label: m.console_permission_roles_manage,
			description: m.console_permission_roles_manage_text
		}
	]
]);

const permissionListFormat = localizedListFormat({ type: 'conjunction' });

function namePermission(key: string): string {
	return PERMISSION_TEXTS.get(key)?.label() ?? key;
}

export function listPermissionNames(keys: readonly string[]): string {
	return permissionListFormat().format(keys.map(namePermission));
}

export function describePermission({ key, description }: CatalogPermission): PermissionDescription {
	const text = PERMISSION_TEXTS.get(key);
	return text
		? { label: text.label(), description: text.description(), translated: true }
		: { label: key, description, translated: false };
}
