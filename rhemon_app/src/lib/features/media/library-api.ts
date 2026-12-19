// SPDX-License-Identifier: AGPL-3.0-only

import {
	getApiJson,
	interpretResult,
	isRecord,
	loadPublicApiJson,
	readAll,
	sendApiJson,
	type ApiOutcome,
	type ApiPath
} from '#lib/api/client.ts';
import { uploadApiFile } from '#lib/api/upload.ts';
import { CSRF_TOKEN_HEADER } from '#lib/features/auth/api.ts';
import type { AssetId } from '#lib/features/documents/types.ts';
import { readExternalUrl, readVariants, type MediaVariant } from './api.ts';

const MEDIA_STATUSES = [
	'uploading',
	'pending',
	'processing',
	'ready',
	'failed',
	'removed'
] as const;

export type MediaStatus = (typeof MEDIA_STATUSES)[number];

export type MediaVisibility = 'unpublished' | 'public';

export interface MediaAttribution {
	description: string;
	creator: string;
	sourceUrl: string | null;
	license: string | null;
	licenseUrl: string | null;
}

export interface LibraryMedia {
	id: AssetId;
	status: MediaStatus;
	visibility: MediaVisibility;
	contentType: string | null;
	byteSize: number;
	width: number | null;
	height: number | null;
	attribution: MediaAttribution;
	failure: string | null;
	createdAt: string;
	releasedAt: string | null;
	publishedAt: string | null;
	variants: readonly MediaVariant[];
}

export interface MediaPage {
	media: readonly LibraryMedia[];
	nextCursor: string | null;
}

export type MediaLookup =
	| { id: AssetId; status: 'available'; media: LibraryMedia }
	| { id: AssetId; status: 'removed' | 'missing' };

export interface MediaQuery {
	search: string;
	cursor: string | null;
}

export interface OwnMediaQuery extends MediaQuery {
	status?: MediaStatus;
	visibility?: MediaVisibility;
}

export type AttributionField = 'description' | 'creator' | 'sourceUrl' | 'license';

export type AttributionChanges = Partial<Record<AttributionField, string>>;

export interface MediaUploadOptions {
	signal: AbortSignal;
	onProgress: (sentBytes: number) => void;
}

export interface MediaApi {
	listOwn: (query: OwnMediaQuery, signal: AbortSignal) => Promise<ApiOutcome<MediaPage>>;
	listPublic: (query: MediaQuery, signal: AbortSignal) => Promise<ApiOutcome<MediaPage>>;
	resolveOwn: (ids: readonly AssetId[]) => Promise<ApiOutcome<readonly MediaLookup[]>>;
	resolvePublic: (ids: readonly AssetId[]) => Promise<ApiOutcome<readonly MediaLookup[]>>;
	upload: (
		csrfToken: string,
		file: Blob,
		options: MediaUploadOptions
	) => Promise<ApiOutcome<LibraryMedia>>;
	updateAttribution: (
		csrfToken: string,
		id: AssetId,
		changes: AttributionChanges
	) => Promise<ApiOutcome<LibraryMedia>>;
	release: (csrfToken: string, id: AssetId) => Promise<ApiOutcome<LibraryMedia>>;
	withdrawRelease: (csrfToken: string, id: AssetId) => Promise<ApiOutcome<LibraryMedia>>;
	delete: (csrfToken: string, id: AssetId) => Promise<ApiOutcome<true>>;
}

export const UPLOAD_CONTENT_TYPES: readonly string[] = ['image/jpeg', 'image/png', 'image/webp'];

export const ATTRIBUTION_LIMITS = { description: 2000, creator: 300, sourceUrl: 2000 } as const;

export const MAX_SEARCH_LENGTH = 100;

const PAGE_SIZE = 30;
const REQUEST_TIMEOUT_MS = 30_000;

const REQUEST_FIELDS: Readonly<Record<AttributionField, string>> = {
	description: 'description',
	creator: 'creator',
	sourceUrl: 'source_url',
	license: 'license'
};

export function findAttributionField(name: unknown): AttributionField | undefined {
	return (Object.keys(REQUEST_FIELDS) as AttributionField[]).find(
		(field) => REQUEST_FIELDS[field] === name
	);
}

function mediaPath(id: AssetId): ApiPath {
	return `/api/v1/media/${encodeURIComponent(id)}`;
}

function limitDuration(signal?: AbortSignal): AbortSignal {
	const timeout = AbortSignal.timeout(REQUEST_TIMEOUT_MS);
	return signal ? AbortSignal.any([signal, timeout]) : timeout;
}

function authorize(csrfToken: string): Record<string, string> {
	return { [CSRF_TOKEN_HEADER]: csrfToken };
}

function isNullable(value: unknown, type: 'string' | 'number'): boolean {
	return value === null || typeof value === type;
}

function isMediaStatus(value: unknown): value is MediaStatus {
	return (MEDIA_STATUSES as readonly unknown[]).includes(value);
}

function readAttribution(value: unknown): MediaAttribution | null {
	if (!isRecord(value)) return null;
	const { description, creator, source_url: sourceUrl, license, license_url: licenseUrl } = value;
	if (typeof description !== 'string' || typeof creator !== 'string') return null;
	return {
		description,
		creator,
		sourceUrl: readExternalUrl(sourceUrl) ?? null,
		license: typeof license === 'string' ? license : null,
		licenseUrl: readExternalUrl(licenseUrl) ?? null
	};
}

export function readLibraryMedia(value: unknown): LibraryMedia | null {
	if (!isRecord(value)) return null;
	const { id, status, visibility, byte_size: byteSize, created_at: createdAt } = value;
	const attribution = readAttribution(value.attribution);
	if (typeof id !== 'string' || !isMediaStatus(status) || attribution === null) return null;
	if (visibility !== 'unpublished' && visibility !== 'public') return null;
	if (typeof byteSize !== 'number' || typeof createdAt !== 'string') return null;
	const texts = [value.content_type, value.failure, value.released_at, value.published_at];
	if (!texts.every((text) => isNullable(text, 'string'))) return null;
	if (![value.width, value.height].every((size) => isNullable(size, 'number'))) return null;
	return {
		id,
		status,
		visibility,
		contentType: value.content_type as string | null,
		byteSize,
		width: value.width as number | null,
		height: value.height as number | null,
		attribution,
		failure: value.failure as string | null,
		createdAt,
		releasedAt: value.released_at as string | null,
		publishedAt: value.published_at as string | null,
		variants: readVariants(id, value.variants)
	};
}

function readPage(body: unknown): MediaPage | null {
	if (!isRecord(body)) return null;
	const media = readAll(body.media, readLibraryMedia);
	const nextCursor = body.next_cursor;
	if (media === null || (nextCursor !== null && typeof nextCursor !== 'string')) return null;
	return { media, nextCursor };
}

function readLookup(value: unknown): MediaLookup | null {
	if (!isRecord(value) || typeof value.id !== 'string') return null;
	const { id, status } = value;
	if (status === 'removed' || status === 'missing') return { id, status };
	const media = status === 'available' ? readLibraryMedia(value.media) : null;
	return media === null ? null : { id, status: 'available', media };
}

function readLookups(body: unknown): MediaLookup[] | null {
	return isRecord(body) ? readAll(body.media, readLookup) : null;
}

function readMediaResponse(body: unknown): LibraryMedia | null {
	return isRecord(body) ? readLibraryMedia(body.media) : null;
}

function formatQuery(query: OwnMediaQuery): string {
	const parameters = new URLSearchParams({ limit: String(PAGE_SIZE) });
	const search = query.search.trim();
	if (search !== '') parameters.set('q', search);
	if (query.status) parameters.set('status', query.status);
	if (query.visibility) parameters.set('visibility', query.visibility);
	if (query.cursor !== null) parameters.set('cursor', query.cursor);
	return parameters.toString();
}

function formatIds(ids: readonly AssetId[]): string {
	return ids.map(encodeURIComponent).join(',');
}

export const mediaApi: MediaApi = {
	async listOwn(query, signal) {
		const path: ApiPath = `/api/v1/account/media?${formatQuery(query)}`;
		return interpretResult(await getApiJson(path, limitDuration(signal)), readPage);
	},

	async listPublic(query, signal) {
		const path: ApiPath = `/api/v1/media?${formatQuery(query)}`;
		const result = await loadPublicApiJson(fetch, path, limitDuration(signal), 'no-cache');
		return interpretResult(result, readPage);
	},

	async resolveOwn(ids) {
		const path: ApiPath = `/api/v1/account/media/resolve?ids=${formatIds(ids)}`;
		return interpretResult(await getApiJson(path, limitDuration()), readLookups);
	},

	async resolvePublic(ids) {
		const path: ApiPath = `/api/v1/media/resolve?ids=${formatIds(ids)}`;
		const result = await loadPublicApiJson(fetch, path, limitDuration(), 'no-cache');
		return interpretResult(result, readLookups);
	},

	async upload(csrfToken, file, options) {
		const headers = { ...authorize(csrfToken), 'Content-Type': file.type };
		const result = await uploadApiFile('/api/v1/media', file, { ...options, headers });
		return interpretResult(result, readMediaResponse);
	},

	async updateAttribution(csrfToken, id, changes) {
		const payload = Object.fromEntries(
			Object.entries(changes).map(([field, value]) => [
				REQUEST_FIELDS[field as AttributionField],
				value
			])
		);
		const headers = authorize(csrfToken);
		const result = await sendApiJson('PATCH', mediaPath(id), payload, headers, limitDuration());
		return interpretResult(result, readMediaResponse);
	},

	async release(csrfToken, id) {
		const path: ApiPath = `${mediaPath(id)}/release`;
		const headers = authorize(csrfToken);
		const result = await sendApiJson('POST', path, undefined, headers, limitDuration());
		return interpretResult(result, readMediaResponse);
	},

	async withdrawRelease(csrfToken, id) {
		const path: ApiPath = `${mediaPath(id)}/release`;
		const headers = authorize(csrfToken);
		const result = await sendApiJson('DELETE', path, undefined, headers, limitDuration());
		return interpretResult(result, readMediaResponse);
	},

	async delete(csrfToken, id) {
		const headers = authorize(csrfToken);
		const result = await sendApiJson('DELETE', mediaPath(id), undefined, headers, limitDuration());
		return interpretResult(result, () => true);
	}
};
