// SPDX-License-Identifier: AGPL-3.0-only

import { localizedNumberFormat } from '#lib/i18n/formatting.ts';
import { m } from '#lib/paraglide/messages.js';
import { describeRedactionCategory } from '../redactions/categories.ts';
import type { MediaStatus, MediaVisibility, ModeratedMedia } from './api.ts';

const STATUS_LABELS: Record<MediaStatus, () => string> = {
	uploading: m.console_media_status_uploading,
	pending: m.console_media_status_pending,
	processing: m.console_media_status_processing,
	ready: m.console_media_status_ready,
	failed: m.console_media_status_failed,
	removed: m.console_media_status_removed
};

const VISIBILITY_LABELS: Record<MediaVisibility, () => string> = {
	unpublished: m.console_media_visibility_unpublished,
	public: m.console_media_visibility_public
};

const CONTENT_TYPE_LABELS: ReadonlyMap<string, string> = new Map([
	['image/jpeg', 'JPEG'],
	['image/png', 'PNG'],
	['image/webp', 'WebP']
]);

const BYTES_PER_KILOBYTE = 1000;
const BYTES_PER_MEGABYTE = 1_000_000;

const sizeFormats = {
	byte: localizedNumberFormat({ style: 'unit', unit: 'byte', unitDisplay: 'short' }),
	kilobyte: localizedNumberFormat({
		style: 'unit',
		unit: 'kilobyte',
		unitDisplay: 'short',
		maximumFractionDigits: 0
	}),
	megabyte: localizedNumberFormat({
		style: 'unit',
		unit: 'megabyte',
		unitDisplay: 'short',
		maximumFractionDigits: 1
	})
};

export function describeMediaStatus(status: MediaStatus): string {
	return STATUS_LABELS[status]();
}

export function describeMediaVisibility(visibility: MediaVisibility): string {
	return VISIBILITY_LABELS[visibility]();
}

export function describeRemovalReason(reason: string): string {
	return describeRedactionCategory(reason);
}

export function describeContentType(contentType: string | null): string {
	if (contentType === null) return m.console_media_unknown();
	return CONTENT_TYPE_LABELS.get(contentType) ?? contentType;
}

export function formatByteSize(bytes: number): string {
	if (bytes < BYTES_PER_KILOBYTE) return sizeFormats.byte().format(bytes);
	if (bytes < BYTES_PER_MEGABYTE) {
		return sizeFormats.kilobyte().format(bytes / BYTES_PER_KILOBYTE);
	}
	return sizeFormats.megabyte().format(bytes / BYTES_PER_MEGABYTE);
}

export function describeDimensions(media: ModeratedMedia): string {
	if (media.width === null || media.height === null) return m.console_media_unknown();
	return m.console_media_dimensions_value({ width: media.width, height: media.height });
}

export function describeUsage(media: ModeratedMedia): string {
	const { revisions, articles, profiles, capped } = media.usedBy;
	if (revisions === 0 && profiles === 0) return m.console_media_unused();
	if (capped) return m.console_media_usage_capped({ revisions, articles, profiles });
	return m.console_media_usage({ revisions, articles, profiles });
}
