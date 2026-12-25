// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';

type Describe = () => string;

const ACTION_LABELS: ReadonlyMap<string, Describe> = new Map([
	['account.restricted', m.console_audit_action_account_restricted],
	['account.restriction_lifted', m.console_audit_action_account_restriction_lifted],
	['article.protected', m.console_audit_action_article_protected],
	['article.protection_lifted', m.console_audit_action_article_protection_lifted],
	['comment.removed', m.console_audit_action_comment_removed],
	['comment.restored', m.console_audit_action_comment_restored],
	['administrator.granted', m.console_audit_action_administrator_granted],
	['admission.granted', m.console_audit_action_admission_granted],
	['admission.withdrawn', m.console_audit_action_admission_withdrawn],
	['invitation.created', m.console_audit_action_invitation_created],
	['invitation.revoked', m.console_audit_action_invitation_revoked],
	['instance.access_changed', m.console_audit_action_instance_access_changed],
	['instance.registration_changed', m.console_audit_action_instance_registration_changed],
	['role.created', m.console_audit_action_role_created],
	['role.renamed', m.console_audit_action_role_renamed],
	['role.deleted', m.console_audit_action_role_deleted],
	['role.permission_granted', m.console_audit_action_role_permission_granted],
	['role.permission_revoked', m.console_audit_action_role_permission_revoked],
	['role.assigned', m.console_audit_action_role_assigned],
	['role.unassigned', m.console_audit_action_role_unassigned],
	['media.removed', m.console_audit_action_media_removed],
	['bot.created', m.console_audit_action_bot_created],
	['bot.capability_granted', m.console_audit_action_bot_capability_granted],
	['bot.capability_revoked', m.console_audit_action_bot_capability_revoked],
	['bot.capability_request_declined', m.console_audit_action_bot_capability_request_declined],
	['bot.disabled', m.console_audit_action_bot_disabled],
	['bot.enabled', m.console_audit_action_bot_enabled],
	['bot.retired', m.console_audit_action_bot_retired],
	['bot.rules_accepted', m.console_audit_action_bot_rules_accepted],
	['bot.token_created', m.console_audit_action_bot_token_created],
	['bot.token_revoked', m.console_audit_action_bot_token_revoked],
	['bot.tokens_revoked', m.console_audit_action_bot_tokens_revoked],
	['content.redacted', m.console_audit_action_content_redacted],
	['content.redaction_replayed', m.console_audit_action_content_redaction_replayed],
	['redaction_register.initialized', m.console_audit_action_register_initialized],
	['redaction_register.adopted', m.console_audit_action_register_adopted],
	['report.case_viewed', m.console_audit_action_report_case_viewed],
	['report.updated', m.console_audit_action_report_updated],
	['report.case_file_deleted', m.console_audit_action_report_case_file_deleted]
]);

const DOMAIN_LABELS: ReadonlyMap<string, Describe> = new Map([
	['account.*', m.console_audit_domain_account],
	['admission.*', m.console_audit_domain_admission],
	['invitation.*', m.console_audit_domain_invitation],
	['instance.*', m.console_audit_domain_instance],
	['article.*', m.console_audit_domain_article],
	['comment.*', m.console_audit_domain_comment],
	['bot.*', m.console_audit_domain_bot],
	['role.*', m.console_audit_domain_role],
	['content.*', m.console_audit_domain_content],
	['redaction_register.*', m.console_audit_domain_register],
	['report.*', m.console_audit_domain_report]
]);

const TARGET_LABELS: ReadonlyMap<string, Describe> = new Map([
	['identity', m.console_audit_target_identity],
	['role', m.console_audit_target_role],
	['media', m.console_audit_target_media],
	['redaction', m.console_audit_target_redaction],
	['redaction_register', m.console_audit_target_register],
	['report_case', m.console_audit_target_report_case],
	['article', m.console_audit_target_article],
	['comment', m.console_audit_target_comment],
	['profile', m.console_audit_target_profile],
	['invitation', m.console_audit_target_invitation],
	['instance', m.console_audit_target_instance]
]);

const FILTERABLE_TARGETS = [
	'article',
	'comment',
	'identity',
	'invitation',
	'instance',
	'role',
	'media',
	'redaction',
	'redaction_register',
	'report_case'
];

export interface FilterOption {
	value: string;
	label: string;
}

export function describeAuditAction(action: string): string {
	return ACTION_LABELS.get(action)?.() ?? action;
}

export function isKnownAuditAction(action: string): boolean {
	return ACTION_LABELS.has(action);
}

export function describeTargetType(type: string): string {
	return TARGET_LABELS.get(type)?.() ?? type;
}

function withCurrentValue(options: FilterOption[], current: string): FilterOption[] {
	if (current === '' || options.some(({ value }) => value === current)) return options;
	return [...options, { value: current, label: current }];
}

export function listActionOptions(current: string): FilterOption[] {
	const options = [...DOMAIN_LABELS, ...ACTION_LABELS].map(([value, describe]) => ({
		value,
		label: describe()
	}));
	return withCurrentValue(
		[{ value: '', label: m.console_audit_action_any() }, ...options],
		current
	);
}

export function listTargetOptions(current: string): FilterOption[] {
	const options = FILTERABLE_TARGETS.map((value) => ({ value, label: describeTargetType(value) }));
	return withCurrentValue(
		[{ value: '', label: m.console_audit_target_any() }, ...options],
		current
	);
}
