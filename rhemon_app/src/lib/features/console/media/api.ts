// SPDX-License-Identifier: AGPL-3.0-only

import {
	getApiJson,
	interpretResult,
	isRecord,
	type ApiOutcome,
	type ApiResult
} from '#lib/api/client.ts';
import { readOptionalTimestamp, readTimestamp } from '#lib/api/timestamps.ts';
import { readCursorPage, type CursorPage } from '../cursor-list.svelte.ts';
import { readIdentityReference, type IdentityReference } from '../identities/api.ts';
import { readOptionalText } from '../notice/record.ts';
import { isOneOf } from '../reports/types.ts';
import { sendConsoleChange } from '../send-change.ts';
import { readCount, readOptionalCount } from '../values.ts';

export const MEDIA_STATUSES = [
	'uploading',
	'pending',
	'processing',
	'ready',
	'failed',
	'removed'
] as const;
export const MEDIA_VISIBILITIES = ['unpublished', 'public'] as const;
export const MEDIA_REMOVAL_REASONS = ['copyright', 'illegal', 'privacy', 'other'] as const;

export type MediaStatus = (typeof MEDIA_STATUSES)[number];
export type MediaVisibility = (typeof MEDIA_VISIBILITIES)[number];
export type MediaRemovalReason = (typeof MEDIA_REMOVAL_REASONS)[number];

export interface MediaUsage {
	revisions: number;
	articles: number;
	profiles: number;
	capped: boolean;
}

export interface ModeratedMedia {
	id: string;
	owner: IdentityReference;
	status: MediaStatus;
	visibility: MediaVisibility;
	released: boolean;
	createdAt: string;
	removedAt: string | null;
	removalReason: string | null;
	byteSize: number;
	contentType: string | null;
	width: number | null;
	height: number | null;
	usedBy: MediaUsage;
}

export interface MediaFilter {
	owner: IdentityReference | null;
	status: MediaStatus | null;
	visibility: MediaVisibility | null;
}

export interface MediaRemoval {
	reason: MediaRemovalReason;
	caseReference: string | null;
}

const MEDIA_PAGE_SIZE = 25;

function readUsage(value: unknown): MediaUsage | null {
	if (!isRecord(value)) return null;
	const revisions = readCount(value.revisions);
	const articles = readCount(value.articles);
	const profiles = readCount(value.profiles);
	const capped = value.capped ?? false;
	if (revisions === null || articles === null || profiles === null) return null;
	if (typeof capped !== 'boolean') return null;
	return { revisions, articles, profiles, capped };
}

export function readModeratedMedia(value: unknown): ModeratedMedia | null {
	if (!isRecord(value) || typeof value.id !== 'string') return null;
	const owner = readIdentityReference(value.owner);
	const createdAt = readTimestamp(value.created_at);
	const removedAt = readOptionalTimestamp(value.removed_at);
	const removalReason = readOptionalText(value.removal_reason);
	const byteSize = readCount(value.byte_size);
	const contentType = readOptionalText(value.content_type);
	const width = readOptionalCount(value.width);
	const height = readOptionalCount(value.height);
	const usedBy = readUsage(value.used_by);
	const { status, visibility, released } = value;
	if (owner === null || createdAt === null || byteSize === null || usedBy === null) return null;
	if (!isOneOf(MEDIA_STATUSES, status) || !isOneOf(MEDIA_VISIBILITIES, visibility)) return null;
	if (typeof released !== 'boolean' || removedAt === undefined) return null;
	if (removalReason === undefined || contentType === undefined) return null;
	if (width === undefined || height === undefined) return null;
	return {
		id: value.id,
		owner,
		status,
		visibility,
		released,
		createdAt,
		removedAt,
		removalReason,
		byteSize,
		contentType,
		width,
		height,
		usedBy
	};
}

export function createMediaQuery(filter: MediaFilter, cursor: string | null): string {
	const query = new URLSearchParams({ limit: String(MEDIA_PAGE_SIZE) });
	if (filter.owner) query.set('owner', filter.owner.id);
	if (filter.status) query.set('status', filter.status);
	if (filter.visibility) query.set('visibility', filter.visibility);
	if (cursor !== null) query.set('cursor', cursor);
	return query.toString();
}

export async function loadModeratedMedia(
	filter: MediaFilter,
	cursor: string | null
): Promise<ApiOutcome<CursorPage<ModeratedMedia>>> {
	return interpretResult(
		await getApiJson(`/api/v1/media/moderation?${createMediaQuery(filter, cursor)}`),
		(body) => readCursorPage(body, 'media', readModeratedMedia)
	);
}

export function removeMedia(mediaId: string, removal: MediaRemoval): Promise<ApiResult> {
	return sendConsoleChange('POST', `/api/v1/media/${encodeURIComponent(mediaId)}/removal`, {
		reason: removal.reason,
		case_reference: removal.caseReference
	});
}

export function isPreviewable(media: ModeratedMedia): boolean {
	return media.status === 'ready' && media.visibility === 'public';
}
