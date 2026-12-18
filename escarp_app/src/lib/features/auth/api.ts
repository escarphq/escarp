// SPDX-License-Identifier: AGPL-3.0-only

import { getApiJson, postApiJson, type ApiFailure, type ApiResult } from '#lib/api/client.ts';

export interface RegistrationRequest {
	username: string;
	displayName: string | null;
	email: string;
	password: string;
}

export interface VerificationEmailRequest {
	username: string;
	email: string;
}

export interface SignInRequest {
	identifier: string;
	password: string;
}

export interface Account {
	id: string;
	username: string;
	displayName: string;
}

export type SignInResult = { ok: true; account: Account } | { ok: false; failure: ApiFailure };

export type AccountLookup =
	| { kind: 'signed-in'; account: Account }
	| { kind: 'signed-out' }
	| { kind: 'failed'; failure: ApiFailure };

export type SignOutResult = { ok: true } | { ok: false; failure: ApiFailure };

const CSRF_TOKEN_HEADER = 'X-CSRF-Token';
const UNEXPECTED_RESPONSE: ApiFailure = {
	kind: 'error',
	status: 200,
	code: 'unexpected_response',
	retryAfterSeconds: null
};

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

export async function signOut(): Promise<SignOutResult> {
	const session = await getApiJson('/api/v1/auth/session');
	if (!session.ok) return isUnauthenticated(session.failure) ? { ok: true } : session;

	const csrfToken = readCsrfToken(session.body);
	if (csrfToken === null) return { ok: false, failure: UNEXPECTED_RESPONSE };

	const result = await postApiJson('/api/v1/auth/logout', undefined, {
		[CSRF_TOKEN_HEADER]: csrfToken
	});
	if (!result.ok && !isUnauthenticated(result.failure)) return result;
	return { ok: true };
}

export function registerAccount(request: RegistrationRequest): Promise<ApiResult> {
	return postApiJson('/api/v1/auth/register', {
		username: request.username,
		display_name: request.displayName ?? undefined,
		email: request.email,
		password: request.password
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

function isUnauthenticated(failure: ApiFailure): boolean {
	return failure.kind === 'error' && failure.status === 401;
}

function readAccount(body: unknown): Account | null {
	if (!isRecord(body) || !isRecord(body.account)) return null;
	const { id, username, display_name: displayName } = body.account;
	if (typeof id !== 'string' || typeof username !== 'string' || typeof displayName !== 'string') {
		return null;
	}
	return { id, username, displayName };
}

function readCsrfToken(body: unknown): string | null {
	if (!isRecord(body)) return null;
	return typeof body.csrf_token === 'string' ? body.csrf_token : null;
}

function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === 'object' && value !== null;
}
