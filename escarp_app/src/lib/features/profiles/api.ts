// SPDX-License-Identifier: AGPL-3.0-only

import { error } from '@sveltejs/kit';
import {
	interpretResult,
	isRecord,
	loadPublicApiJson,
	type ApiFetch,
	type ApiOutcome
} from '#lib/api/client.ts';
import type { ImageCredit } from '#lib/features/articles/types.ts';
import { readBadgeSummary, type BadgeSummary } from '#lib/features/badges/types.ts';
import type { AssetId } from '#lib/features/documents/types.ts';
import { readCredit, readVariants, type MediaVariant } from '#lib/features/media/api.ts';

export interface ProfileAvatar {
	mediaId: AssetId;
	credit: ImageCredit;
	variants: readonly MediaVariant[];
}

export interface PublicProfile {
	username: string;
	displayName: string;
	biography: string;
	avatar: ProfileAvatar | null;
	registeredAt: string;
	badges: readonly BadgeSummary[];
}

export async function loadPublicProfile(
	fetch: ApiFetch,
	username: string
): Promise<ApiOutcome<PublicProfile>> {
	const path = `/api/v1/users/${encodeURIComponent(username)}` as const;
	return interpretResult(
		await loadPublicApiJson(fetch, path, undefined, 'no-cache'),
		readPublicProfile
	);
}

export function requireProfile(outcome: ApiOutcome<PublicProfile>): PublicProfile {
	if (outcome.ok) return outcome.value;
	const { failure } = outcome;
	if (failure.kind === 'error' && failure.status === 404) error(404, 'Profile not found');
	error(503, 'Profile temporarily unavailable');
}

export function readProfileAvatar(value: unknown): ProfileAvatar | null | undefined {
	if (value === null) return null;
	if (!isRecord(value) || typeof value.media_id !== 'string') return undefined;
	const credit = readCredit(value.attribution);
	const variants = readVariants(value.media_id, value.variants);
	if (credit === undefined || variants.length === 0) return undefined;
	return { mediaId: value.media_id, credit, variants };
}

function readPublicProfile(body: unknown): PublicProfile | null {
	if (!isRecord(body) || !isRecord(body.user)) return null;
	const { username, display_name: displayName, biography, registered_at: registeredAt } = body.user;
	if (
		typeof username !== 'string' ||
		typeof displayName !== 'string' ||
		typeof biography !== 'string' ||
		typeof registeredAt !== 'string' ||
		!Array.isArray(body.user.badges)
	) {
		return null;
	}
	return {
		username,
		displayName,
		biography,
		avatar: readProfileAvatar(body.user.avatar) ?? null,
		registeredAt,
		badges: body.user.badges.map(readBadgeSummary).filter((badge) => badge !== null)
	};
}
