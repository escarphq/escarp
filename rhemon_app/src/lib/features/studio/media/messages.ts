// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import { describeRetryDelay } from '#lib/features/auth/failures.ts';
import { describeConnectionProblem, describeUnreachable } from '../connection-messages.ts';
import { ATTRIBUTION_LIMITS, type AttributionField } from '#lib/features/media/library-api.ts';
import type { AccessState } from './media-access.svelte.ts';
import { describeFailedProcessing, formatByteSize } from './media-state.ts';
import type { MediaUpload, UploadProblem } from './media-uploads.svelte.ts';

const MESSAGES: Readonly<Record<string, string>> = {
	unauthenticated: 'You are signed out. Sign in and try again.',
	other_account: 'You are signed in with a different account than the one that owns this draft.',
	unsupported_media_type: 'The file is not a JPEG, PNG or WebP image.',
	request_body_too_large: 'The file is larger than this Rhemon instance accepts.',
	upload_incomplete: 'The upload was interrupted. Try again.',
	request_timeout: 'The upload took too long. Try again, or use a smaller image.',
	media_released:
		'The image is already released, so its details cannot change. Withdraw the release first.',
	media_published: 'The image is already published, so this is no longer possible.',
	media_removed: 'The image was removed from Rhemon.',
	media_not_ready: 'The image is still being processed.',
	media_processing: 'The image is still being processed. Try again in a moment.',
	media_license_required: 'Choose a license first.',
	media_attribution_required:
		'The license requires more information about the origin of the image.',
	media_in_use: 'The image is still used in your drafts or your private profile page.',
	invalid_search: 'Use at most 100 characters.',
	not_found: 'The image does not exist any longer.'
};

const INVALID_FIELDS: Readonly<Record<AttributionField, string>> = {
	description: `Use at most ${ATTRIBUTION_LIMITS.description} characters without control characters.`,
	creator: `Use at most ${ATTRIBUTION_LIMITS.creator} characters on a single line.`,
	sourceUrl: 'Enter a complete http or https address.',
	license: 'Choose a license from the list.'
};

const ACCESS_MESSAGES: Readonly<Record<Exclude<AccessState, 'open'>, string>> = {
	'signed-out': 'Sign in to use your own images.',
	'other-account':
		'You are signed in with a different account than the one that owns this draft. Sign in with that account to use its images.'
};

export const UNSUPPORTED_TYPE = 'Only JPEG, PNG and WebP images can be uploaded.';

export function describeAccess(state: Exclude<AccessState, 'open'>): string {
	return ACCESS_MESSAGES[state];
}

export function describeInvalidField(field: AttributionField): string {
	return INVALID_FIELDS[field];
}

function describeQuota(failure: ApiFailure): string {
	const details = failure.kind === 'error' ? failure.details : undefined;
	const { items, quota_items: quotaItems, quota_bytes: quotaBytes } = details ?? {};
	if (typeof items === 'number' && typeof quotaItems === 'number' && items >= quotaItems) {
		return `Your library holds the maximum of ${quotaItems} images. Delete images you no longer need.`;
	}
	const size = typeof quotaBytes === 'number' ? ` of ${formatByteSize(quotaBytes)}` : '';
	return `The image does not fit into your storage${size}. Delete images you no longer need.`;
}

export function describeMediaFailure(failure: ApiFailure): string {
	if (failure.kind === 'unreachable') return describeUnreachable();
	const connectionProblem = describeConnectionProblem(failure);
	const { code, retryAfterSeconds } = failure;
	if (code === 'media_quota_exceeded') return describeQuota(failure);
	if (code === 'rate_limited' || code === 'service_busy') {
		return `Rhemon is busy right now. Try again ${describeRetryDelay(retryAfterSeconds)}.`;
	}
	return (
		MESSAGES[code] ??
		connectionProblem ??
		`Rhemon reported a problem (${code.replaceAll('_', ' ')}).`
	);
}

export function describeUploadProblem(problem: UploadProblem): string {
	switch (problem.kind) {
		case 'unsupported-type':
			return UNSUPPORTED_TYPE;
		case 'not-processed':
			return problem.media
				? describeFailedProcessing(problem.media)
				: 'The uploaded image is not available any longer.';
		case 'rejected':
			return problem.failure.kind === 'unreachable'
				? 'The upload was interrupted. If this happens again, the file may be too large.'
				: describeMediaFailure(problem.failure);
	}
}

export function describeUploadProgress(upload: MediaUpload, access: AccessState): string {
	switch (upload.phase) {
		case 'waiting':
			return access === 'open' ? 'Waiting' : 'Waiting until you sign in';
		case 'sending':
			return upload.progress < 1 ? `Uploading ${Math.floor(upload.progress * 100)}%` : 'Checking';
		case 'processing':
		case 'finished':
			return 'Processing';
		case 'failed':
			return upload.problem ? describeUploadProblem(upload.problem) : 'Failed';
	}
}
