// SPDX-License-Identifier: AGPL-3.0-only

import {
	getApiJson,
	isRecord,
	sendApiJson,
	UNEXPECTED_RESPONSE,
	type ApiFailure,
	type ApiPath,
	type ApiResult
} from '#lib/api/client.ts';
import { CSRF_TOKEN_HEADER, loadCsrfToken } from '#lib/features/auth/api.ts';
import { readBadgeSummary, type BadgeSummary } from '#lib/features/badges/types.ts';
import type { AssetId } from '#lib/features/documents/types.ts';
import { readDefaultAvatarColor } from '#lib/features/profiles/avatar.ts';
import { readProfileAvatar, type ProfileAvatar } from '#lib/features/profiles/api.ts';

export type Loaded<T> = { ok: true; value: T } | { ok: false; failure: ApiFailure };

export interface AccountDetails {
	username: string;
	displayName: string;
	email: string | null;
	emailVerified: boolean;
	registeredAt: string;
}

export interface OwnProfile {
	username: string;
	displayName: string;
	biography: string;
	defaultAvatarColor: number;
	avatar: ProfileAvatar | null;
	version: number;
}

export interface ProfileChanges {
	displayName?: string;
	biography?: string;
	avatarMediaId?: AssetId | null;
}

export interface PasswordChange {
	currentPassword: string;
	newPassword: string;
}

export interface SessionDetails {
	id: string;
	userAgent: string | null;
	createdAt: string;
	lastSeenAt: string;
	current: boolean;
}

export interface OwnBadge extends BadgeSummary {
	awardedAt: string | null;
	expiresAt: string | null;
	selectable: boolean;
}

export interface OwnBadges {
	badges: OwnBadge[];
	featuredLimit: number;
}

type MutationMethod = 'POST' | 'PUT' | 'PATCH' | 'DELETE';

export async function loadAccountDetails(): Promise<Loaded<AccountDetails>> {
	return parse(await getApiJson('/api/v1/account'), readAccountDetails);
}

export async function loadProfile(): Promise<Loaded<OwnProfile>> {
	return parse(await getApiJson('/api/v1/account/profile'), readOwnProfile);
}

export async function updateProfile(
	version: number,
	changes: ProfileChanges
): Promise<Loaded<OwnProfile>> {
	const result = await sendAccountChange('PATCH', '/api/v1/account/profile', {
		version,
		display_name: changes.displayName,
		biography: changes.biography,
		avatar_media_id: changes.avatarMediaId
	});
	return parse(result, readOwnProfile);
}

export async function changePassword(change: PasswordChange): Promise<Loaded<number>> {
	const result = await sendAccountChange('POST', '/api/v1/account/password', {
		current_password: change.currentPassword,
		new_password: change.newPassword
	});
	return parse(result, readRevokedSessions);
}

export async function loadSessions(): Promise<Loaded<SessionDetails[]>> {
	return parse(await getApiJson('/api/v1/auth/sessions'), (body) =>
		isRecord(body) ? readList(body.sessions, readSession) : null
	);
}

export async function revokeSession(id: string): Promise<Loaded<null>> {
	const result = await sendAccountChange(
		'DELETE',
		`/api/v1/auth/sessions/${encodeURIComponent(id)}`
	);
	return result.ok ? { ok: true, value: null } : result;
}

export async function revokeOtherSessions(): Promise<Loaded<number>> {
	return parse(
		await sendAccountChange('DELETE', '/api/v1/auth/sessions/others'),
		readRevokedSessions
	);
}

export async function loadOwnBadges(): Promise<Loaded<OwnBadges>> {
	return parse(await getApiJson('/api/v1/account/badges'), readOwnBadges);
}

export async function saveFeaturedBadges(badgeIds: readonly string[]): Promise<Loaded<OwnBadges>> {
	const result = await sendAccountChange('PUT', '/api/v1/account/badges/featured', {
		badges: badgeIds
	});
	return parse(result, readOwnBadges);
}

export async function sendAccountChange(
	method: MutationMethod,
	path: ApiPath,
	payload?: unknown
): Promise<ApiResult> {
	const csrfToken = await loadCsrfToken();
	if (!csrfToken.ok) return csrfToken;
	return sendApiJson(method, path, payload, { [CSRF_TOKEN_HEADER]: csrfToken.token });
}

function parse<T>(result: ApiResult, read: (body: unknown) => T | null): Loaded<T> {
	if (!result.ok) return result;
	const value = read(result.body);
	return value === null ? { ok: false, failure: UNEXPECTED_RESPONSE } : { ok: true, value };
}

function readList<T>(value: unknown, read: (item: unknown) => T | null): T[] | null {
	if (!Array.isArray(value)) return null;
	const items = value.map(read);
	return items.every((item): item is T => item !== null) ? items : null;
}

function readAccountDetails(body: unknown): AccountDetails | null {
	if (!isRecord(body) || !isRecord(body.account)) return null;
	const {
		username,
		display_name: displayName,
		email,
		email_verified: emailVerified,
		registered_at: registeredAt
	} = body.account;
	if (
		typeof username !== 'string' ||
		typeof displayName !== 'string' ||
		(typeof email !== 'string' && email !== null) ||
		typeof emailVerified !== 'boolean' ||
		typeof registeredAt !== 'string'
	) {
		return null;
	}
	return { username, displayName, email, emailVerified, registeredAt };
}

function readOwnProfile(body: unknown): OwnProfile | null {
	if (!isRecord(body) || !isRecord(body.profile)) return null;
	const { username, display_name: displayName, biography, version } = body.profile;
	const avatar = readProfileAvatar(body.profile.avatar);
	if (
		typeof username !== 'string' ||
		typeof displayName !== 'string' ||
		typeof biography !== 'string' ||
		typeof version !== 'number' ||
		avatar === undefined
	) {
		return null;
	}
	const defaultAvatarColor = readDefaultAvatarColor(body.profile.default_avatar_color);
	return { username, displayName, biography, defaultAvatarColor, avatar, version };
}

function readRevokedSessions(body: unknown): number | null {
	if (!isRecord(body) || typeof body.revoked_sessions !== 'number') return null;
	return body.revoked_sessions;
}

function readSession(value: unknown): SessionDetails | null {
	if (!isRecord(value)) return null;
	const {
		id,
		user_agent: userAgent,
		created_at: createdAt,
		last_seen_at: lastSeenAt,
		current
	} = value;
	if (
		typeof id !== 'string' ||
		(typeof userAgent !== 'string' && userAgent !== null) ||
		typeof createdAt !== 'string' ||
		typeof lastSeenAt !== 'string' ||
		typeof current !== 'boolean'
	) {
		return null;
	}
	return { id, userAgent, createdAt, lastSeenAt, current };
}

function readOwnBadge(value: unknown): OwnBadge | null {
	const summary = readBadgeSummary(value);
	if (summary === null || !isRecord(value)) return null;
	const { awarded_at: awardedAt, expires_at: expiresAt, selectable } = value;
	if (
		(typeof awardedAt !== 'string' && awardedAt !== null) ||
		(typeof expiresAt !== 'string' && expiresAt !== null) ||
		typeof selectable !== 'boolean'
	) {
		return null;
	}
	return { ...summary, awardedAt, expiresAt, selectable };
}

function readOwnBadges(body: unknown): OwnBadges | null {
	if (!isRecord(body) || typeof body.featured_limit !== 'number') return null;
	const badges = readList(body.badges, readOwnBadge);
	return badges === null ? null : { badges, featuredLimit: body.featured_limit };
}
