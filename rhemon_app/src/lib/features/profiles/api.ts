// SPDX-License-Identifier: AGPL-3.0-only

import { error } from '@sveltejs/kit';
import {
	getApiJson,
	interpretResult,
	isRecord,
	loadPublicApiJson,
	type ApiFetch,
	type ApiOutcome
} from '#lib/api/client.ts';
import { readTimestamp } from '#lib/api/timestamps.ts';
import { readDocument } from '#lib/features/articles/api.ts';
import { readLicence, type Licence } from '#lib/features/articles/licence.ts';
import type { ImageCredit } from '#lib/features/articles/types.ts';
import { readBadgeSummary, type BadgeSummary } from '#lib/features/badges/types.ts';
import { readContentLanguage } from '#lib/features/documents/content-language.ts';
import type { ArticleDocument, AssetId } from '#lib/features/documents/types.ts';
import { readCredit, readVariants, type MediaVariant } from '#lib/features/media/api.ts';
import { readDefaultAvatarColor } from './avatar.ts';

export interface ProfileAvatar {
	mediaId: AssetId;
	credit: ImageCredit;
	variants: readonly MediaVariant[];
}

const BOT_STATES = ['active', 'paused', 'disabled', 'retired'] as const;

export type BotState = (typeof BOT_STATES)[number];

const BOT_CAPABILITIES = ['articles.create', 'articles.edit'] as const;

export type BotCapability = (typeof BOT_CAPABILITIES)[number];

export interface PublicBot {
	description: string;
	sourceUrl: string | null;
	owner: string | null;
	state: BotState | null;
	capabilities: readonly BotCapability[];
	createdAt: string | null;
}

export interface PublicProfile {
	username: string;
	displayName: string;
	biography: string;
	defaultAvatarColor: number;
	avatar: ProfileAvatar | null;
	registeredAt: string;
	badges: readonly BadgeSummary[];
	bot?: PublicBot;
}

export type ProfileDocumentLoad =
	| { status: 'published'; document: ArticleDocument; language: string; licence: Licence | null }
	| { status: 'none' | 'unavailable' };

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

export async function loadPublicProfileDocument(
	fetch: ApiFetch,
	username: string
): Promise<ProfileDocumentLoad> {
	const path = `/api/v1/users/${encodeURIComponent(username)}/document` as const;
	const outcome = interpretResult(
		await loadPublicApiJson(fetch, path, undefined, 'no-cache'),
		readProfileDocument
	);
	if (outcome.ok) return { status: 'published', ...outcome.value };
	const { failure } = outcome;
	const missing = failure.kind === 'error' && failure.status === 404;
	return { status: missing ? 'none' : 'unavailable' };
}

export async function isOwnProfileDocumentPrivate(): Promise<boolean> {
	const result = await getApiJson('/api/v1/account/profile/document');
	if (!result.ok || !isRecord(result.body) || !isRecord(result.body.profile_document)) return false;
	return result.body.profile_document.visibility === 'private';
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

function readProfileDocument(
	body: unknown
): { document: ArticleDocument; language: string; licence: Licence | null } | null {
	if (!isRecord(body) || !isRecord(body.profile_document)) return null;
	const { profile_document: published } = body;
	const document = readDocument(published.document);
	if (document === null) return null;
	const language = readContentLanguage(published.language);
	return { document, language, licence: readLicence(published.licence) };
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
		defaultAvatarColor: readDefaultAvatarColor(body.user.default_avatar_color),
		avatar: readProfileAvatar(body.user.avatar) ?? null,
		registeredAt,
		badges: body.user.badges.map(readBadgeSummary).filter((badge) => badge !== null),
		bot: readPublicBot(body.user.bot)
	};
}

function readPublicBot(value: unknown): PublicBot | undefined {
	if (!isRecord(value)) return undefined;
	const { description, source_url: sourceUrl, owner, state, capabilities, created_at } = value;
	return {
		description: typeof description === 'string' ? description : '',
		sourceUrl: readSourceUrl(sourceUrl),
		owner: isRecord(owner) && typeof owner.username === 'string' ? owner.username : null,
		state: BOT_STATES.find((known) => known === state) ?? null,
		capabilities: BOT_CAPABILITIES.filter(
			(known) => Array.isArray(capabilities) && capabilities.includes(known)
		),
		createdAt: readTimestamp(created_at)
	};
}

function readSourceUrl(value: unknown): string | null {
	const url = typeof value === 'string' ? URL.parse(value) : null;
	if (url === null || url.username !== '' || url.password !== '') return null;
	return url.protocol === 'https:' ? url.href : null;
}
