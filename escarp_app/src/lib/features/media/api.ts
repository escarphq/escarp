// SPDX-License-Identifier: AGPL-3.0-only

import { isRecord, loadPublicApiJson, type ApiFetch } from '#lib/api/client.ts';
import type { ImageCredit } from '#lib/features/articles/types.ts';
import type { AssetId } from '#lib/features/documents/types.ts';
import type { MediaSource, ResolvedMedia } from '#lib/features/reader/media.ts';
import { describeLicense } from './licenses.ts';

export type MediaResolution =
	{ status: 'available'; media: ResolvedMedia } | { status: 'removed' | 'missing' | 'unavailable' };

const VARIANT_NAMES: readonly string[] = ['small', 'medium', 'large'];
const DEFAULT_VARIANT = 'medium';
const VARIANT_CONTENT_TYPES: ReadonlySet<string> = new Set(['image/jpeg', 'image/webp']);
const EXTERNAL_PROTOCOLS: ReadonlySet<string> = new Set(['http:', 'https:']);

export interface MediaVariant {
	name: string;
	url: string;
	width: number;
	height: number;
}

export const MAX_MEDIA_PER_RESOLVE = 100;

export async function resolvePublicMedia(
	fetch: ApiFetch,
	assetIds: readonly AssetId[],
	signal?: AbortSignal
): Promise<Record<AssetId, MediaResolution>> {
	const result = await loadPublicApiJson(
		fetch,
		`/api/v1/media/resolve?ids=${assetIds.map(encodeURIComponent).join(',')}`,
		signal
	);
	const entries = result.ok ? readResolvedEntries(result.body) : new Map<string, MediaResolution>();
	return Object.fromEntries(
		assetIds.map((assetId) => [
			assetId,
			entries.get(assetId.toLowerCase()) ?? { status: 'unavailable' }
		])
	);
}

function readResolvedEntries(body: unknown): Map<string, MediaResolution> {
	const entries = new Map<string, MediaResolution>();
	if (!isRecord(body) || !Array.isArray(body.media)) return entries;
	for (const entry of body.media) {
		if (!isRecord(entry) || typeof entry.id !== 'string') continue;
		entries.set(entry.id.toLowerCase(), readResolvedEntry(entry.id, entry));
	}
	return entries;
}

function readResolvedEntry(id: string, entry: Record<string, unknown>): MediaResolution {
	if (entry.status === 'removed') return { status: 'removed' };
	if (entry.status === 'missing') return { status: 'missing' };
	if (entry.status !== 'available') return { status: 'unavailable' };
	return readAvailableMedia(id, entry.media);
}

function readAvailableMedia(id: string, media: unknown): MediaResolution {
	if (!isRecord(media) || media.id !== id) return { status: 'unavailable' };
	if (media.status !== 'ready' || media.visibility !== 'public') return { status: 'missing' };

	const variants = readVariants(id, media.variants);
	const credit = readCredit(media.attribution);
	if (!credit) return { status: 'unavailable' };

	const resolved = createResolvedMedia(variants, credit);
	return resolved ? { status: 'available', media: resolved } : { status: 'missing' };
}

export function createResolvedMedia(
	variants: readonly MediaVariant[],
	credit: ImageCredit | undefined
): ResolvedMedia | undefined {
	const fallback = variants.find((variant) => variant.name === DEFAULT_VARIANT) ?? variants.at(-1);
	const largest = variants.at(-1);
	if (!fallback || !largest) return undefined;
	const sources: MediaSource[] = variants.map(({ url, width }) => ({ url, width }));
	return { src: fallback.url, width: largest.width, height: largest.height, credit, sources };
}

export function readVariants(id: string, value: unknown): MediaVariant[] {
	if (!Array.isArray(value)) return [];
	const variants: MediaVariant[] = [];
	for (const entry of value) {
		if (!isRecord(entry)) continue;
		const { name, url, width, height, content_type: contentType } = entry;
		if (typeof name !== 'string' || !VARIANT_NAMES.includes(name)) continue;
		if (typeof contentType !== 'string' || !VARIANT_CONTENT_TYPES.has(contentType)) continue;
		if (url !== `/api/v1/media/${encodeURIComponent(id)}/variants/${name}`) continue;
		if (!isPositiveInteger(width) || !isPositiveInteger(height)) continue;
		variants.push({ name, url, width, height });
	}
	return variants.sort((a, b) => a.width - b.width);
}

function isPositiveInteger(value: unknown): value is number {
	return typeof value === 'number' && Number.isInteger(value) && value > 0;
}

export function readExternalUrl(value: unknown): string | undefined {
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

export function readCredit(value: unknown): ImageCredit | undefined {
	if (!isRecord(value)) return undefined;
	const license = readText(value.license);
	if (license === undefined) return undefined;
	return {
		author: readText(value.creator) ?? '',
		license: describeLicense(license),
		licenseUrl: readExternalUrl(value.license_url),
		sourceUrl: readExternalUrl(value.source_url)
	};
}
