// SPDX-License-Identifier: AGPL-3.0-only

import {
	getApiJson,
	interpretResult,
	isRecord,
	readAll,
	sendApiJson,
	type ApiFailure,
	type ApiOutcome,
	type ApiPath
} from '#lib/api/client.ts';
import { describeSettingsFailure } from '#lib/features/account-settings/failures.ts';
import { readArticle, readString, type PublishedArticle } from '#lib/features/articles/api.ts';
import { formatRevisionTimestamp } from '#lib/features/articles/format.ts';
import {
	readRequiredConsent,
	toLicencePayload,
	type Licence,
	type LicenceConsentState
} from '#lib/features/articles/licence.ts';
import { CSRF_TOKEN_HEADER, loadCsrfToken } from '#lib/features/auth/api.ts';
import { describeRetryDelay } from '#lib/features/auth/failures.ts';
import { m } from '#lib/paraglide/messages.js';

export type RevertStatus = 'applicable' | 'unchanged' | 'conflict';

export interface RevertibleChange {
	id: string;
	status: RevertStatus;
	reason: string | null;
}

export interface RevertPreview {
	baseRevisionId: string;
	changes: RevertibleChange[];
}

export interface RevertRequest {
	article: string;
	revisionId: string;
	baseRevisionId: string;
	changeIds: readonly string[];
	summary: string;
	licence?: Licence;
}

export type RevertConflicts = ReadonlyMap<string, string | null>;

export type RevertFailure =
	| { kind: 'outdated'; message: string }
	| { kind: 'conflict'; conflicts: RevertConflicts; message: string }
	| { kind: 'consent'; consent: LicenceConsentState; message: string }
	| { kind: 'blocked'; message: string };

export type RevertResult =
	{ ok: true; article: PublishedArticle } | { ok: false; failure: RevertFailure };

export const MAX_REVERT_SUMMARY_LENGTH = 500;

const REQUEST_TIMEOUT_MS = 30_000;

export async function loadRevertPreview(
	article: string,
	revisionId: string
): Promise<ApiOutcome<RevertPreview>> {
	const result = await getApiJson(
		revertPath(article, revisionId),
		AbortSignal.timeout(REQUEST_TIMEOUT_MS)
	);
	return interpretResult(result, readRevertPreview);
}

export function readRevertPreview(body: unknown): RevertPreview | null {
	if (!isRecord(body)) return null;
	const baseRevisionId = readString(body.base_revision_id);
	const changes = readAll(body.changes, readRevertibleChange);
	return baseRevisionId === null || changes === null ? null : { baseRevisionId, changes };
}

export async function publishRevert(request: RevertRequest): Promise<RevertResult> {
	const token = await loadCsrfToken(AbortSignal.timeout(REQUEST_TIMEOUT_MS));
	if (!token.ok) return { ok: false, failure: describeRevertFailure(token.failure) };
	const summary = request.summary.trim();
	const result = await sendApiJson(
		'POST',
		revertPath(request.article, request.revisionId),
		{
			base_revision_id: request.baseRevisionId,
			changes: request.changeIds,
			...(summary ? { summary } : {}),
			...(request.licence ? { licence: toLicencePayload(request.licence) } : {})
		},
		{ [CSRF_TOKEN_HEADER]: token.token },
		AbortSignal.timeout(REQUEST_TIMEOUT_MS)
	);
	const outcome = interpretResult(result, readArticle);
	if (outcome.ok) return { ok: true, article: outcome.value };
	return { ok: false, failure: describeRevertFailure(outcome.failure) };
}

export function describeRevertFailure(failure: ApiFailure): RevertFailure {
	const consent = readRequiredConsent(failure);
	if (consent) return { kind: 'consent', consent, message: m.licence_consent_error() };
	if (failure.kind === 'error') {
		switch (failure.code) {
			case 'revision_conflict':
				return { kind: 'outdated', message: m.comparison_revert_error_outdated() };
			case 'revert_conflict':
				return {
					kind: 'conflict',
					conflicts: readConflicts(failure.details),
					message: m.comparison_revert_error_conflict()
				};
			case 'nothing_to_revert':
				return { kind: 'blocked', message: m.comparison_revert_error_nothing() };
			case 'invalid_changes':
				return { kind: 'blocked', message: m.comparison_revert_error_changes() };
			case 'article_protected':
				return {
					kind: 'blocked',
					message: joinSentences(
						m.comparison_revert_error_protected(),
						describeExpiry(failure.details, (date) => m.comparison_revert_protected_until({ date }))
					)
				};
			case 'account_restricted':
				return {
					kind: 'blocked',
					message: joinSentences(
						m.comparison_revert_error_restricted(),
						describeReason(failure.details),
						describeExpiry(failure.details, (date) =>
							m.comparison_revert_restricted_until({ date })
						)
					)
				};
			case 'invalid_summary':
				return { kind: 'blocked', message: m.revision_restore_error_summary() };
			case 'media_removed':
			case 'unavailable_media':
			case 'media_not_ready':
			case 'media_not_released':
				return { kind: 'blocked', message: m.comparison_revert_error_media() };
			case 'redacted_title':
				return { kind: 'blocked', message: m.comparison_revert_error_title() };
			case 'unsupported_document':
			case 'unsupported_schema_version':
				return { kind: 'blocked', message: m.comparison_revert_error_unsupported() };
			case 'redacted_content':
			case 'invalid_redaction_marker':
				return { kind: 'blocked', message: m.redaction_failed_content() };
			case 'rate_limited':
				return {
					kind: 'blocked',
					message: m.revision_restore_error_rate_limited({
						delay: describeRetryDelay(failure.retryAfterSeconds)
					})
				};
		}
	}
	return { kind: 'blocked', message: describeSettingsFailure(failure) };
}

export function describeRevertReason({ status, reason }: Omit<RevertibleChange, 'id'>): string {
	if (status === 'unchanged') return m.comparison_revert_reason_unchanged();
	switch (reason) {
		case 'changed_since':
			return m.comparison_revert_reason_changed();
		case 'missing_element':
			return m.comparison_revert_reason_element();
		case 'missing_parent':
			return m.comparison_revert_reason_parent();
		case 'dependent_change':
			return m.comparison_revert_reason_dependent();
		case 'redacted':
			return m.comparison_revert_reason_redacted();
		case 'invalid_result':
			return m.comparison_revert_reason_invalid();
		default:
			return m.comparison_revert_reason_unknown();
	}
}

function revertPath(article: string, revisionId: string): ApiPath {
	return `/api/v1/articles/${encodeURIComponent(article)}/revisions/${encodeURIComponent(revisionId)}/revert`;
}

function readRevertibleChange(value: unknown): RevertibleChange | null {
	if (!isRecord(value)) return null;
	const id = readString(value.id);
	if (id === null) return null;
	const status =
		value.status === 'applicable' || value.status === 'unchanged' ? value.status : 'conflict';
	return { id, status, reason: readString(value.reason) };
}

function readConflicts(details: Readonly<Record<string, unknown>> | undefined): RevertConflicts {
	const conflicts = new Map<string, string | null>();
	if (!Array.isArray(details?.changes)) return conflicts;
	for (const change of details.changes) {
		if (isRecord(change) && typeof change.id === 'string') {
			conflicts.set(change.id, readString(change.reason));
		}
	}
	return conflicts;
}

function describeReason(details: Readonly<Record<string, unknown>> | undefined): string {
	const reason = readString(details?.reason)?.trim();
	return reason ? m.comparison_revert_restricted_reason({ reason }) : '';
}

function describeExpiry(
	details: Readonly<Record<string, unknown>> | undefined,
	describe: (date: string) => string
): string {
	const expiresAt = readString(details?.expires_at);
	if (expiresAt === null || Number.isNaN(Date.parse(expiresAt))) return '';
	return describe(formatRevisionTimestamp(expiresAt));
}

function joinSentences(...sentences: string[]): string {
	return sentences.filter(Boolean).join(' ');
}
