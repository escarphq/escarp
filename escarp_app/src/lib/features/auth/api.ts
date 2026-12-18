// SPDX-License-Identifier: AGPL-3.0-only

import { postApiJson, type ApiResult } from '#lib/api/client.ts';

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

export function signIn(request: SignInRequest): Promise<ApiResult> {
	return postApiJson('/api/v1/auth/login', {
		identifier: request.identifier,
		password: request.password
	});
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
