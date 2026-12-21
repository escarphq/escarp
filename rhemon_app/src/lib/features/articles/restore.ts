// SPDX-License-Identifier: AGPL-3.0-only

import { interpretResult, sendApiJson, type ApiFailure } from '#lib/api/client.ts';
import { describeSettingsFailure } from '#lib/features/account-settings/failures.ts';
import { CSRF_TOKEN_HEADER, loadCsrfToken } from '#lib/features/auth/api.ts';
import { describeRetryDelay } from '#lib/features/auth/failures.ts';
import { m } from '#lib/paraglide/messages.js';
import { readArticle, type PublishedArticle } from './api.ts';
import {
	readRequiredConsent,
	toLicencePayload,
	type Licence,
	type LicenceConsentState
} from './licence.ts';

export interface RestoreRequest {
	article: string;
	revisionId: string;
	baseRevisionId: string;
	summary: string;
	licence?: Licence;
}

export type RestoreFailure =
	| { kind: 'outdated'; message: string }
	| { kind: 'current'; message: string }
	| { kind: 'consent'; consent: LicenceConsentState; message: string }
	| { kind: 'blocked'; message: string };

export type RestoreResult =
	{ ok: true; article: PublishedArticle } | { ok: false; failure: RestoreFailure };

export const MAX_RESTORE_SUMMARY_LENGTH = 500;

const REQUEST_TIMEOUT_MS = 30_000;

export async function restoreRevision(request: RestoreRequest): Promise<RestoreResult> {
	const token = await loadCsrfToken(AbortSignal.timeout(REQUEST_TIMEOUT_MS));
	if (!token.ok) return { ok: false, failure: describeRestoreFailure(token.failure) };
	const summary = request.summary.trim();
	const result = await sendApiJson(
		'POST',
		`/api/v1/articles/${encodeURIComponent(request.article)}/revisions/${encodeURIComponent(request.revisionId)}/restore`,
		{
			base_revision_id: request.baseRevisionId,
			...(summary ? { summary } : {}),
			...(request.licence ? { licence: toLicencePayload(request.licence) } : {})
		},
		{ [CSRF_TOKEN_HEADER]: token.token },
		AbortSignal.timeout(REQUEST_TIMEOUT_MS)
	);
	const outcome = interpretResult(result, readArticle);
	if (outcome.ok) return { ok: true, article: outcome.value };
	return { ok: false, failure: describeRestoreFailure(outcome.failure) };
}

export function describeRestoreFailure(failure: ApiFailure): RestoreFailure {
	const consent = readRequiredConsent(failure);
	if (consent) return { kind: 'consent', consent, message: m.licence_consent_error() };
	if (failure.kind === 'error') {
		switch (failure.code) {
			case 'revision_conflict':
				return { kind: 'outdated', message: m.revision_restore_error_conflict() };
			case 'revision_is_current':
				return { kind: 'current', message: m.revision_restore_error_current() };
			case 'media_removed':
				return {
					kind: 'blocked',
					message: m.revision_restore_error_media({ count: countMedia(failure.details) })
				};
			case 'redacted_content':
			case 'invalid_redaction_marker':
				return { kind: 'blocked', message: m.redaction_failed_content() };
			case 'redacted_title':
				return { kind: 'blocked', message: m.revision_restore_error_title() };
			case 'invalid_summary':
				return { kind: 'blocked', message: m.revision_restore_error_summary() };
			case 'unsupported_document':
			case 'unsupported_schema_version':
				return { kind: 'blocked', message: m.revision_restore_error_unsupported() };
			case 'restore_limit_reached':
				return {
					kind: 'blocked',
					message: m.revision_restore_error_limit({
						delay: describeRetryDelay(failure.retryAfterSeconds)
					})
				};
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

function countMedia(details: Readonly<Record<string, unknown>> | undefined): number {
	const mediaIds = details?.media_ids;
	return Array.isArray(mediaIds) && mediaIds.length > 0 ? mediaIds.length : 1;
}
