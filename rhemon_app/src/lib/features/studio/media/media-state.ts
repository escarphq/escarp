// SPDX-License-Identifier: AGPL-3.0-only

import { localizedDateTimeFormat } from '#lib/i18n/formatting.ts';
import { m } from '#lib/paraglide/messages.js';
import type { ImageCredit } from '#lib/features/articles/types.ts';
import type { AssetId } from '#lib/features/documents/types.ts';
import { createResolvedMedia } from '#lib/features/media/api.ts';
import { describeLicense, findLicense } from '#lib/features/media/licenses.ts';
import type {
	AttributionField,
	LibraryMedia,
	MediaAttribution
} from '#lib/features/media/library-api.ts';
import type { MediaProblem, ResolvedMedia } from '#lib/features/reader/media.ts';

export type MediaEntry =
	| { kind: 'loading' | 'missing' | 'unavailable' }
	| { kind: 'removed'; media: LibraryMedia | undefined }
	| { kind: 'available'; media: LibraryMedia; resolved: ResolvedMedia | undefined };

export type MediaTone = 'neutral' | 'progress' | 'attention' | 'ready' | 'public' | 'danger';

export interface MediaCondition {
	label: string;
	detail: string;
	tone: MediaTone;
}

export interface ReleaseBlocker {
	field: AttributionField;
	message: string;
}

const PROCESSING_FAILURES: Readonly<Record<string, () => string>> = {
	invalid_image: m.studio_media_state_failure_invalid_image,
	image_too_large: m.studio_media_state_failure_image_too_large,
	processing_failed: m.studio_media_state_failure_processing_failed
};

const uploadedFormat = localizedDateTimeFormat({ dateStyle: 'medium', timeStyle: 'short' });

const BYTE_UNITS = ['KB', 'MB', 'GB'] as const;
const BYTES_PER_UNIT = 1024;

export function normalizeId(id: AssetId): AssetId {
	return id.toLowerCase();
}

export function listUniqueIds(ids: readonly AssetId[]): AssetId[] {
	return [...new Set(ids.map(normalizeId))];
}

export function isInProgress(media: LibraryMedia): boolean {
	return (
		media.status === 'uploading' || media.status === 'pending' || media.status === 'processing'
	);
}

export function isEditable(media: LibraryMedia): boolean {
	return media.visibility === 'unpublished' && media.status !== 'removed';
}

export function isReleasable(media: LibraryMedia): boolean {
	return (
		media.status === 'ready' && media.visibility === 'unpublished' && media.releasedAt === null
	);
}

export function describeAbsentMedia(entry: MediaEntry | undefined): string {
	if (entry === undefined || entry.kind === 'loading') return m.studio_figure_loading();
	if (entry.kind === 'removed') return m.studio_figure_removed();
	return entry.kind === 'missing' ? m.studio_figure_missing() : m.studio_figure_load_failed();
}

export function describeFailedProcessing(media: LibraryMedia): string {
	return (PROCESSING_FAILURES[media.failure ?? ''] ?? PROCESSING_FAILURES.processing_failed)();
}

export function describeCondition(media: LibraryMedia): MediaCondition {
	switch (media.status) {
		case 'removed':
			return {
				label: m.studio_media_state_removed_label(),
				detail: m.studio_media_state_removed_detail(),
				tone: 'danger'
			};
		case 'failed':
			return {
				label: m.studio_media_state_failed_label(),
				detail: describeFailedProcessing(media),
				tone: 'danger'
			};
		case 'uploading':
			return {
				label: m.studio_media_state_uploading_label(),
				detail: m.studio_media_state_uploading_detail(),
				tone: 'progress'
			};
		case 'pending':
		case 'processing':
			return {
				label: m.studio_media_state_processing_label(),
				detail: m.studio_media_state_processing_detail(),
				tone: 'progress'
			};
		case 'ready':
			return describeReadyCondition(media);
	}
}

function describeReadyCondition(media: LibraryMedia): MediaCondition {
	if (media.visibility === 'public') {
		return {
			label: m.studio_media_state_published_label(),
			detail: m.studio_media_state_published_detail(),
			tone: 'public'
		};
	}
	if (media.releasedAt !== null) {
		return {
			label: m.studio_media_state_released_label(),
			detail: m.studio_media_state_released_detail(),
			tone: 'ready'
		};
	}
	return {
		label: m.studio_media_state_private_label(),
		detail: m.studio_media_state_private_detail(),
		tone: 'neutral'
	};
}

export function findReleaseBlocker(attribution: MediaAttribution): ReleaseBlocker | undefined {
	const license = findLicense(attribution.license);
	if (!license)
		return { field: 'license', message: m.studio_media_failure_media_license_required() };
	if (license.requires === 'creator' && attribution.creator === '') {
		return {
			field: 'creator',
			message: m.studio_media_blocker_creator({ license: license.label })
		};
	}
	if (license.requires === 'sourceUrl' && attribution.sourceUrl === null) {
		return { field: 'sourceUrl', message: m.studio_media_blocker_source_url() };
	}
	return undefined;
}

function formatUploadTime(media: LibraryMedia): string {
	return uploadedFormat().format(new Date(media.createdAt));
}

export function describeMedia(media: LibraryMedia): string {
	const [description] = media.attribution.description.trim().split('\n', 1);
	return description || m.studio_media_describe_fallback({ time: formatUploadTime(media) });
}

export function listMediaFacts(media: LibraryMedia): { label: string; value: string }[] {
	const { width, height, contentType } = media;
	return [
		...(width !== null && height !== null
			? [{ label: m.studio_media_fact_size(), value: `${width} × ${height} px` }]
			: []),
		...(contentType === null
			? []
			: [
					{
						label: m.studio_media_fact_original(),
						value: contentType.replace('image/', '').toUpperCase()
					}
				]),
		{ label: m.studio_media_fact_file_size(), value: formatByteSize(media.byteSize) },
		{ label: m.studio_media_fact_uploaded(), value: formatUploadTime(media) }
	];
}

export function formatByteSize(bytes: number): string {
	let value = bytes / BYTES_PER_UNIT;
	let unit = 0;
	while (value >= BYTES_PER_UNIT && unit < BYTE_UNITS.length - 1) {
		value /= BYTES_PER_UNIT;
		unit += 1;
	}
	return `${value < 10 ? Math.max(value, 0.1).toFixed(1) : Math.round(value)} ${BYTE_UNITS[unit]}`;
}

export function findThumbnail(media: LibraryMedia): string | undefined {
	return media.status === 'ready' ? media.variants[0]?.url : undefined;
}

function createCredit(attribution: MediaAttribution): ImageCredit | undefined {
	if (attribution.license === null) return undefined;
	return {
		author: attribution.creator,
		license: describeLicense(attribution.license),
		licenseUrl: attribution.licenseUrl ?? undefined,
		sourceUrl: attribution.sourceUrl ?? undefined
	};
}

export function createMediaEntry(media: LibraryMedia): MediaEntry {
	if (media.status === 'removed') return { kind: 'removed', media };
	const resolved =
		media.status === 'ready'
			? createResolvedMedia(media.variants, createCredit(media.attribution))
			: undefined;
	return { kind: 'available', media, resolved };
}

export function readMedia(entry: MediaEntry | undefined): LibraryMedia | undefined {
	return entry?.kind === 'available' || entry?.kind === 'removed' ? entry.media : undefined;
}

export function findMediaProblem(entry: MediaEntry | undefined): MediaProblem | undefined {
	if (entry === undefined) return 'loading';
	if (entry.kind !== 'available') return entry.kind;
	if (entry.resolved) return undefined;
	if (entry.media.status === 'failed') return 'failed';
	return isInProgress(entry.media) ? 'processing' : 'unavailable';
}
