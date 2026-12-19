// SPDX-License-Identifier: AGPL-3.0-only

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

const PROCESSING_FAILURES: Readonly<Record<string, string>> = {
	invalid_image: 'The file is damaged or is not a valid image.',
	image_too_large: 'The image has more pixels than Escarp accepts.',
	processing_failed: 'Escarp could not process the image.'
};

const REMOVED: MediaCondition = {
	label: 'Removed',
	detail: 'This image was removed from Escarp and is not delivered any longer.',
	tone: 'danger'
};

const UPLOADED_FORMAT = new Intl.DateTimeFormat('en', { dateStyle: 'medium', timeStyle: 'short' });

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

export function describeFailedProcessing(media: LibraryMedia): string {
	return PROCESSING_FAILURES[media.failure ?? ''] ?? PROCESSING_FAILURES.processing_failed;
}

export function describeCondition(media: LibraryMedia): MediaCondition {
	switch (media.status) {
		case 'removed':
			return REMOVED;
		case 'failed':
			return { label: 'Failed', detail: describeFailedProcessing(media), tone: 'danger' };
		case 'uploading':
			return { label: 'Uploading', detail: 'The upload is not complete yet.', tone: 'progress' };
		case 'pending':
		case 'processing':
			return {
				label: 'Processing',
				detail: 'Escarp is preparing the image. This usually takes a few seconds.',
				tone: 'progress'
			};
		case 'ready':
			return describeReadyCondition(media);
	}
}

function describeReadyCondition(media: LibraryMedia): MediaCondition {
	if (media.visibility === 'public') {
		return { label: 'Published', detail: 'Everyone can see and reuse this image.', tone: 'public' };
	}
	if (media.releasedAt !== null) {
		return {
			label: 'Released',
			detail:
				'Only you can see this image. It becomes public when you publish an article that uses it.',
			tone: 'ready'
		};
	}
	return {
		label: 'Private',
		detail: 'Only you can see this image. Release it before you publish an article that uses it.',
		tone: 'neutral'
	};
}

export function findReleaseBlocker(attribution: MediaAttribution): ReleaseBlocker | undefined {
	const license = findLicense(attribution.license);
	if (!license) return { field: 'license', message: 'Choose a license first.' };
	if (license.requires === 'creator' && attribution.creator === '') {
		return { field: 'creator', message: `${license.label} requires the name of the creator.` };
	}
	if (license.requires === 'sourceUrl' && attribution.sourceUrl === null) {
		return { field: 'sourceUrl', message: 'Public domain images require a link to the source.' };
	}
	return undefined;
}

function formatUploadTime(media: LibraryMedia): string {
	return UPLOADED_FORMAT.format(new Date(media.createdAt));
}

export function describeMedia(media: LibraryMedia): string {
	const [description] = media.attribution.description.trim().split('\n', 1);
	return description || `Image from ${formatUploadTime(media)}`;
}

export function listMediaFacts(media: LibraryMedia): { label: string; value: string }[] {
	const { width, height, contentType } = media;
	return [
		...(width !== null && height !== null
			? [{ label: 'Size', value: `${width} × ${height} px` }]
			: []),
		...(contentType === null
			? []
			: [{ label: 'Original', value: contentType.replace('image/', '').toUpperCase() }]),
		{ label: 'File size', value: formatByteSize(media.byteSize) },
		{ label: 'Uploaded', value: formatUploadTime(media) }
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
