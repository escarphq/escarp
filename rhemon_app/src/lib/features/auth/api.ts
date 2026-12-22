// SPDX-License-Identifier: AGPL-3.0-only

import {
	getApiJson,
	isRecord,
	postApiJson,
	UNEXPECTED_RESPONSE,
	type ApiFailure,
	type ApiResult
} from '#lib/api/client.ts';
import { readDefaultAvatarColor } from '#lib/features/profiles/avatar.ts';

export interface RegistrationRequest {
	username: string;
	displayName: string | null;
	email: string;
	password: string;
	invitationCode?: string;
}

export interface VerificationEmailRequest {
	username: string;
	email: string;
}

export interface PasswordResetConfirmation {
	token: string;
	newPassword: string;
}

export interface SignInRequest {
	identifier: string;
	password: string;
}

export interface Account {
	id: string;
	username: string;
	displayName: string;
	defaultAvatarColor: number;
}

export type SignInResult = { ok: true; account: Account } | { ok: false; failure: ApiFailure };

export type AccountLookup =
	| { kind: 'signed-in'; account: Account }
	| { kind: 'signed-out' }
	| { kind: 'failed'; failure: ApiFailure };

export type SignOutResult = { ok: true } | { ok: false; failure: ApiFailure };

export type CsrfTokenLookup = { ok: true; token: string } | { ok: false; failure: ApiFailure };

export const CSRF_TOKEN_HEADER = 'X-CSRF-Token';

export async function signIn(request: SignInRequest): Promise<SignInResult> {
	const result = await postApiJson('/api/v1/auth/login', {
		identifier: request.identifier,
		password: request.password
	});
	if (!result.ok) return result;
	const account = readAccount(result.body);
	return account ? { ok: true, account } : { ok: false, failure: UNEXPECTED_RESPONSE };
}

export async function loadAccount(): Promise<AccountLookup> {
	const result = await getApiJson('/api/v1/account');
	if (!result.ok) {
		return isUnauthenticated(result.failure)
			? { kind: 'signed-out' }
			: { kind: 'failed', failure: result.failure };
	}
	const account = readAccount(result.body);
	return account
		? { kind: 'signed-in', account }
		: { kind: 'failed', failure: UNEXPECTED_RESPONSE };
}

export async function loadCsrfToken(signal?: AbortSignal): Promise<CsrfTokenLookup> {
	const session = await getApiJson('/api/v1/auth/session', signal);
	if (!session.ok) return session;
	const token = readCsrfToken(session.body);
	return token === null ? { ok: false, failure: UNEXPECTED_RESPONSE } : { ok: true, token };
}

export async function signOut(): Promise<SignOutResult> {
	const csrfToken = await loadCsrfToken();
	if (!csrfToken.ok) {
		return isUnauthenticated(csrfToken.failure) ? { ok: true } : csrfToken;
	}

	const result = await postApiJson('/api/v1/auth/logout', undefined, {
		[CSRF_TOKEN_HEADER]: csrfToken.token
	});
	if (!result.ok && !isUnauthenticated(result.failure)) return result;
	return { ok: true };
}

export function registerAccount(request: RegistrationRequest): Promise<ApiResult> {
	return postApiJson('/api/v1/auth/register', {
		username: request.username,
		display_name: request.displayName ?? undefined,
		email: request.email,
		password: request.password,
		invitation_code: request.invitationCode
	});
}

export function confirmEmailVerification(token: string): Promise<ApiResult> {
	return postApiJson('/api/v1/auth/email-verification/confirm', { token });
}

export function requestVerificationEmail(request: VerificationEmailRequest): Promise<ApiResult> {
	return postApiJson('/api/v1/auth/email-verification/resend', {
		username: request.username,
		email: request.email
	});
}

export function requestPasswordReset(email: string): Promise<ApiResult> {
	return postApiJson('/api/v1/auth/password-reset/request', { email });
}

export function confirmPasswordReset(confirmation: PasswordResetConfirmation): Promise<ApiResult> {
	return postApiJson('/api/v1/auth/password-reset/confirm', {
		token: confirmation.token,
		new_password: confirmation.newPassword
	});
}

export function isUnauthenticated(failure: ApiFailure): boolean {
	return failure.kind === 'error' && failure.status === 401;
}

function readAccount(body: unknown): Account | null {
	if (!isRecord(body) || !isRecord(body.account)) return null;
	const { id, username, display_name: displayName } = body.account;
	if (typeof id !== 'string' || typeof username !== 'string' || typeof displayName !== 'string') {
		return null;
	}
	const defaultAvatarColor = readDefaultAvatarColor(body.account.default_avatar_color);
	return { id, username, displayName, defaultAvatarColor };
}

function readCsrfToken(body: unknown): string | null {
	if (!isRecord(body)) return null;
	return typeof body.csrf_token === 'string' ? body.csrf_token : null;
}
