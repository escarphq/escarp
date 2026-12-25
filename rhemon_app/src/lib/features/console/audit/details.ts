// SPDX-License-Identifier: AGPL-3.0-only

import { isRecord } from '#lib/api/client.ts';
import { m } from '#lib/paraglide/messages.js';
import { describeCapability } from '../bots/labels.ts';
import { describeRedactionCategory } from '../redactions/categories.ts';
import { describeTargetType } from './actions.ts';
import { formatRecordTime } from './format.ts';

export interface AuditDetail {
	key: string;
	label: string;
	value: string;
	known: boolean;
}

const COMMAND_LINE = 'command_line';

const DETAIL_LABELS: ReadonlyMap<string, () => string> = new Map([
	['added_permissions', m.console_audit_detail_added_permissions],
	['address_change_reasons', m.console_audit_detail_address_change_reasons],
	['address_replaced', m.console_audit_detail_address_replaced],
	['addresses', m.console_audit_detail_addresses],
	['addresses_unidentified', m.console_audit_detail_addresses_unidentified],
	['admission_source', m.console_audit_detail_admission_source],
	['article_id', m.console_audit_detail_article_id],
	['author_id', m.console_audit_detail_author_id],
	['biography_reset', m.console_audit_detail_biography_reset],
	['capability', m.console_audit_detail_capability],
	['case_reference', m.console_audit_detail_case_reference],
	['category', m.console_audit_detail_category],
	['confirm_irreversible', m.console_audit_detail_confirm_irreversible],
	['count', m.console_audit_detail_count],
	['current', m.console_audit_detail_current],
	['display_name_reset', m.console_audit_detail_display_name_reset],
	['document_redacted', m.console_audit_detail_document_redacted],
	['document_unresolved', m.console_audit_detail_document_unresolved],
	['document_withdrawn', m.console_audit_detail_document_withdrawn],
	['drafts', m.console_audit_detail_drafts],
	['elements', m.console_audit_detail_elements],
	['ended_capabilities', m.console_audit_detail_ended_capabilities],
	['erased', m.console_audit_detail_erased],
	['event', m.console_audit_detail_event],
	['expires_at', m.console_audit_detail_expires_at],
	['fallback_documents', m.console_audit_detail_fallback_documents],
	['fallback_revisions', m.console_audit_detail_fallback_revisions],
	['head_title_redacted', m.console_audit_detail_head_title_redacted],
	['holders', m.console_audit_detail_holders],
	['identity_adopted', m.console_audit_detail_identity_adopted],
	['implied_sources', m.console_audit_detail_implied_sources],
	['kind', m.console_audit_detail_kind],
	['media', m.console_audit_detail_media],
	['media_removals_queued', m.console_audit_detail_media_removals_queued],
	['missing_addresses', m.console_audit_detail_missing_addresses],
	['name', m.console_audit_detail_name],
	['newly_assigned', m.console_audit_detail_newly_assigned],
	['owner_id', m.console_audit_detail_owner_id],
	['permission', m.console_audit_detail_permission],
	['permissions', m.console_audit_detail_permissions],
	['previous', m.console_audit_detail_previous],
	['previous_name', m.console_audit_detail_previous_name],
	['previous_rules_version', m.console_audit_detail_previous_rules_version],
	['protection_id', m.console_audit_detail_protection_id],
	['re_resolved_revisions', m.console_audit_detail_re_resolved_revisions],
	['reason', m.console_audit_detail_reason],
	['redacted_revisions', m.console_audit_detail_redacted_revisions],
	['remapped_revisions', m.console_audit_detail_remapped_revisions],
	['replaced_protection_id', m.console_audit_detail_replaced_protection_id],
	['replay_of', m.console_audit_detail_replay_of],
	['request_id', m.console_audit_detail_request_id],
	['restriction_id', m.console_audit_detail_restriction_id],
	['revoked_tokens', m.console_audit_detail_revoked_tokens],
	['role_created', m.console_audit_detail_role_created],
	['role_id', m.console_audit_detail_role_id],
	['role_name', m.console_audit_detail_role_name],
	['rules_version', m.console_audit_detail_rules_version],
	['scopes', m.console_audit_detail_scopes],
	['skipped_revisions', m.console_audit_detail_skipped_revisions],
	['source', m.console_audit_detail_source],
	['state', m.console_audit_detail_state],
	['status', m.console_audit_detail_status],
	['subject', m.console_audit_detail_subject],
	['subject_missing', m.console_audit_detail_subject_missing],
	['summaries', m.console_audit_detail_summaries],
	['token_id', m.console_audit_detail_token_id],
	['unchanged_revisions', m.console_audit_detail_unchanged_revisions],
	['unresolved_revisions', m.console_audit_detail_unresolved_revisions]
]);

function describeSubject(value: unknown): string | undefined {
	if (!isRecord(value) || typeof value.type !== 'string' || typeof value.id !== 'string') {
		return undefined;
	}
	return Object.keys(value).length === 2
		? `${describeTargetType(value.type)} ${value.id}`
		: undefined;
}

function describePlainValue(value: unknown): string {
	if (typeof value === 'string') return value;
	if (value === null) return m.console_audit_value_none();
	if (typeof value === 'boolean') return value ? m.console_audit_yes() : m.console_audit_no();
	if (Array.isArray(value) && value.every((item) => typeof item === 'string')) {
		return value.length > 0 ? value.join(', ') : m.console_audit_value_none();
	}
	return JSON.stringify(value);
}

const COMMENT_STATE_LABELS: ReadonlyMap<string, () => string> = new Map([
	['hidden', m.console_audit_state_hidden],
	['erased', m.console_audit_state_erased],
	['visible', m.console_audit_state_visible]
]);

const TOKEN_REVOCATION_LABELS: ReadonlyMap<string, () => string> = new Map([
	['owner', m.console_audit_token_reason_owner],
	['moderation', m.console_audit_token_reason_moderation],
	['retired', m.console_audit_token_reason_retired],
	['password_reset', m.console_audit_token_reason_password_reset],
	['password_change', m.console_audit_token_reason_password_change]
]);

const INSTANCE_MODE_LABELS: ReadonlyMap<string, () => string> = new Map([
	['public', m.console_access_public],
	['private', m.console_access_private],
	['open', m.console_access_registration_open],
	['invitation_only', m.console_access_registration_invitation_only],
	['closed', m.console_access_registration_closed]
]);

const VALUE_LABELS: ReadonlyMap<string, ReadonlyMap<string, () => string>> = new Map([
	[
		'admission_source',
		new Map([
			['invitation', m.console_admissions_source_invitation],
			['administrator', m.console_admissions_source_administrator],
			[COMMAND_LINE, m.console_admissions_source_command_line]
		])
	],
	['current', INSTANCE_MODE_LABELS],
	[
		'kind',
		new Map([
			['personal', m.console_invitations_kind_personal],
			['transferable', m.console_invitations_kind_transferable]
		])
	],
	['previous', INSTANCE_MODE_LABELS]
]);

function describeEndTime(value: unknown): string {
	if (value === null) return m.console_audit_value_no_end();
	if (typeof value !== 'string' || Number.isNaN(Date.parse(value)))
		return describePlainValue(value);
	return formatRecordTime(value);
}

function describeKnownValue(key: string, value: unknown): string {
	if (key === 'expires_at') return describeEndTime(value);
	if (key === 'state' && typeof value === 'string') {
		return COMMENT_STATE_LABELS.get(value)?.() ?? value;
	}
	if (key === 'subject') return describeSubject(value) ?? describePlainValue(value);
	const tokenReason =
		key === 'reason' && typeof value === 'string' ? TOKEN_REVOCATION_LABELS.get(value) : undefined;
	if (tokenReason) return tokenReason();
	if ((key === 'category' || key === 'reason') && typeof value === 'string') {
		return describeRedactionCategory(value);
	}
	if (key === 'capability' && typeof value === 'string') return describeCapability(value);
	if (key === 'scopes' && Array.isArray(value) && value.every((item) => typeof item === 'string')) {
		return value.length > 0
			? value.map(describeCapability).join(', ')
			: m.console_audit_value_none();
	}
	if (key === 'source' && value === COMMAND_LINE) return m.console_audit_source_command_line();
	const valueLabels = VALUE_LABELS.get(key);
	if (valueLabels && typeof value === 'string') return valueLabels.get(value)?.() ?? value;
	return describePlainValue(value);
}

export function listAuditDetails(details: Readonly<Record<string, unknown>>): AuditDetail[] {
	return Object.entries(details).map(([key, value]) => {
		const describeLabel = DETAIL_LABELS.get(key);
		if (describeLabel === undefined) {
			return { key, label: key, value: describeRawValue(value), known: false };
		}
		return { key, label: describeLabel(), value: describeKnownValue(key, value), known: true };
	});
}

function describeRawValue(value: unknown): string {
	return typeof value === 'string' ? value : JSON.stringify(value);
}

export function findAuditSubjectName(details: Readonly<Record<string, unknown>>): string | null {
	for (const key of ['role_name', 'name', 'case_reference']) {
		const value = details[key];
		if (typeof value === 'string' && value !== '') return value;
	}
	return null;
}
