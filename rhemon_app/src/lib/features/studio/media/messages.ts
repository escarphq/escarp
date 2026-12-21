// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import { describeRetryDelay } from '#lib/features/auth/failures.ts';
import { m } from '#lib/paraglide/messages.js';
import { describeConnectionProblem, describeUnreachable } from '../connection-messages.ts';
import { ATTRIBUTION_LIMITS, type AttributionField } from '#lib/features/media/library-api.ts';
import type { AccessState } from './media-access.svelte.ts';
import { describeFailedProcessing, formatByteSize } from './media-state.ts';
import type { MediaUpload, UploadProblem } from './media-uploads.svelte.ts';

const MESSAGES: Readonly<Record<string, () => string>> = {
	unauthenticated: m.studio_media_failure_unauthenticated,
	other_account: m.studio_media_failure_other_account,
	unsupported_media_type: m.studio_media_failure_unsupported_media_type,
	request_body_too_large: m.studio_media_failure_request_body_too_large,
	upload_incomplete: m.studio_media_failure_upload_incomplete,
	request_timeout: m.studio_media_failure_request_timeout,
	media_released: m.studio_media_failure_media_released,
	media_published: m.studio_media_failure_media_published,
	media_removed: m.studio_media_failure_media_removed,
	media_not_ready: m.studio_media_failure_media_not_ready,
	media_processing: m.studio_media_failure_media_processing,
	media_license_required: m.studio_media_failure_media_license_required,
	media_attribution_required: m.studio_media_failure_media_attribution_required,
	media_in_use: m.studio_media_failure_media_in_use,
	invalid_search: m.studio_media_failure_invalid_search,
	not_found: m.studio_media_failure_not_found
};

const INVALID_FIELDS: Readonly<Record<AttributionField, () => string>> = {
	description: () => m.studio_media_invalid_description({ limit: ATTRIBUTION_LIMITS.description }),
	creator: () => m.studio_media_invalid_creator({ limit: ATTRIBUTION_LIMITS.creator }),
	sourceUrl: m.studio_media_invalid_source_url,
	license: m.studio_media_invalid_license
};

const ACCESS_MESSAGES: Readonly<Record<Exclude<AccessState, 'open'>, () => string>> = {
	'signed-out': m.studio_media_access_signed_out,
	'other-account': m.studio_media_access_other_account
};

export function describeAccess(state: Exclude<AccessState, 'open'>): string {
	return ACCESS_MESSAGES[state]();
}

export function describeInvalidField(field: AttributionField): string {
	return INVALID_FIELDS[field]();
}

function describeQuota(failure: ApiFailure): string {
	const details = failure.kind === 'error' ? failure.details : undefined;
	const { items, quota_items: quotaItems, quota_bytes: quotaBytes } = details ?? {};
	if (typeof items === 'number' && typeof quotaItems === 'number' && items >= quotaItems) {
		return m.studio_media_failure_quota_items({ items: quotaItems });
	}
	return typeof quotaBytes === 'number'
		? m.studio_media_failure_quota_bytes({ size: formatByteSize(quotaBytes) })
		: m.studio_media_failure_quota_storage();
}

export function describeMediaFailure(failure: ApiFailure): string {
	if (failure.kind === 'unreachable') return describeUnreachable();
	const connectionProblem = describeConnectionProblem(failure);
	const { code, retryAfterSeconds } = failure;
	if (code === 'media_quota_exceeded') return describeQuota(failure);
	if (code === 'rate_limited' || code === 'service_busy') {
		return m.studio_media_failure_busy({ delay: describeRetryDelay(retryAfterSeconds) });
	}
	return (
		MESSAGES[code]?.() ??
		connectionProblem ??
		m.studio_media_failure_other({ code: code.replaceAll('_', ' ') })
	);
}

export function describeUploadProblem(problem: UploadProblem): string {
	switch (problem.kind) {
		case 'unsupported-type':
			return m.studio_media_unsupported_type();
		case 'not-processed':
			return problem.media
				? describeFailedProcessing(problem.media)
				: m.studio_media_upload_unavailable();
		case 'rejected':
			return problem.failure.kind === 'unreachable'
				? m.studio_media_upload_interrupted()
				: describeMediaFailure(problem.failure);
	}
}

export function describeUploadProgress(upload: MediaUpload, access: AccessState): string {
	switch (upload.phase) {
		case 'waiting':
			return access === 'open'
				? m.studio_media_upload_waiting()
				: m.studio_media_upload_waiting_for_sign_in();
		case 'sending':
			return upload.progress < 1
				? m.studio_media_upload_progress({ percent: Math.floor(upload.progress * 100) })
				: m.studio_media_upload_checking();
		case 'processing':
		case 'finished':
			return m.studio_media_upload_processing();
		case 'failed':
			return upload.problem
				? describeUploadProblem(upload.problem)
				: m.studio_media_upload_failed();
	}
}
