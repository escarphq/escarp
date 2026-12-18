// SPDX-License-Identifier: AGPL-3.0-only

import { isRecord, loadPublicApiJson, type ApiFetch } from '#lib/api/client.ts';
import type { ImageCredit } from '#lib/features/articles/types.ts';
import type { AssetId } from '#lib/features/documents/types.ts';
import type { MediaProblem, MediaSource, ResolvedMedia } from '#lib/features/reader/media.ts';

export type MediaResolution =
	{ status: 'available'; media: ResolvedMedia } | { status: MediaProblem };

const VARIANT_NAMES: readonly string[] = ['small', 'medium', 'large'];
const DEFAULT_VARIANT = 'medium';
const VARIANT_CONTENT_TYPES: ReadonlySet<string> = new Set(['image/jpeg', 'image/webp']);
const EXTERNAL_PROTOCOLS: ReadonlySet<string> = new Set(['http:', 'https:']);

const LICENSE_LABELS: Readonly<Record<string, string>> = {
	'CC0-1.0': 'CC0 1.0',
	'CC-BY-4.0': 'CC BY 4.0',
	'CC-BY-SA-4.0': 'CC BY-SA 4.0',
	'public-domain': 'Public domain'
};

interface Variant {
	name: string;
	url: string;
	width: number;
	height: number;
}

export async function loadPublicMedia(
	fetch: ApiFetch,
	assetId: AssetId,
	signal?: AbortSignal
): Promise<MediaResolution> {
	const result = await loadPublicApiJson(
		fetch,
		`/api/v1/media/${encodeURIComponent(assetId)}`,
		signal
	);
	if (!result.ok) {
		if (result.failure.kind === 'unreachable') return { status: 'unavailable' };
		if (result.failure.status === 410) return { status: 'removed' };
		if (result.failure.status === 404) return { status: 'missing' };
		return { status: 'unavailable' };
	}
	return readMediaResponse(assetId, result.body);
}

function readMediaResponse(assetId: AssetId, body: unknown): MediaResolution {
	if (!isRecord(body) || !isRecord(body.media)) return { status: 'unavailable' };
	const { media } = body;
	if (media.id !== assetId) return { status: 'unavailable' };
	if (media.status === 'removed') return { status: 'removed' };
	if (media.status !== 'ready' || media.visibility !== 'public') return { status: 'missing' };

	const variants = readVariants(assetId, media.variants);
	const credit = readCredit(media.attribution);
	if (!credit) return { status: 'unavailable' };

	const fallback = variants.find((variant) => variant.name === DEFAULT_VARIANT) ?? variants.at(-1);
	const largest = variants.at(-1);
	if (!fallback || !largest) return { status: 'missing' };

	const sources: MediaSource[] = variants.map(({ url, width }) => ({ url, width }));
	return {
		status: 'available',
		media: {
			src: fallback.url,
			width: largest.width,
			height: largest.height,
			credit,
			sources
		}
	};
}

function readVariants(assetId: AssetId, value: unknown): Variant[] {
	if (!Array.isArray(value)) return [];
	const variants: Variant[] = [];
	for (const entry of value) {
		if (!isRecord(entry)) continue;
		const { name, url, width, height, content_type: contentType } = entry;
		if (typeof name !== 'string' || !VARIANT_NAMES.includes(name)) continue;
		if (typeof contentType !== 'string' || !VARIANT_CONTENT_TYPES.has(contentType)) continue;
		if (url !== `/api/v1/media/${encodeURIComponent(assetId)}/variants/${name}`) continue;
		if (!isPositiveInteger(width) || !isPositiveInteger(height)) continue;
		variants.push({ name, url, width, height });
	}
	return variants.sort((a, b) => a.width - b.width);
}

function isPositiveInteger(value: unknown): value is number {
	return typeof value === 'number' && Number.isInteger(value) && value > 0;
}

function readExternalUrl(value: unknown): string | undefined {
	if (typeof value !== 'string') return undefined;
	try {
		return EXTERNAL_PROTOCOLS.has(new URL(value).protocol) ? value : undefined;
	} catch {
		return undefined;
	}
}

function readText(value: unknown): string | undefined {
	return typeof value === 'string' && value.trim() !== '' ? value.trim() : undefined;
}

function readCredit(value: unknown): ImageCredit | undefined {
	if (!isRecord(value)) return undefined;
	const license = readText(value.license);
	if (license === undefined) return undefined;
	return {
		author: readText(value.creator) ?? '',
		license: LICENSE_LABELS[license] ?? license,
		licenseUrl: readExternalUrl(value.license_url),
		sourceUrl: readExternalUrl(value.source_url)
	};
}
