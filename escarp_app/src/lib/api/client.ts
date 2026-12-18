// SPDX-License-Identifier: AGPL-3.0-only

export type ApiFailure =
	| { kind: 'error'; status: number; code: string; retryAfterSeconds: number | null }
	| { kind: 'unreachable' };

export type ApiResult = { ok: true } | { ok: false; failure: ApiFailure };

type ApiPath = `/api/v1/${string}`;

const UNKNOWN_ERROR_CODE = 'unknown';

export async function postApiJson(path: ApiPath, payload: unknown): Promise<ApiResult> {
	let response: Response;
	try {
		response = await fetch(path, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			body: JSON.stringify(payload)
		});
	} catch {
		return { ok: false, failure: { kind: 'unreachable' } };
	}

	if (response.ok) return { ok: true };

	return {
		ok: false,
		failure: {
			kind: 'error',
			status: response.status,
			code: await readErrorCode(response),
			retryAfterSeconds: readRetryAfterSeconds(response.headers)
		}
	};
}

async function readErrorCode(response: Response): Promise<string> {
	try {
		const body: unknown = await response.json();
		return extractErrorCode(body) ?? UNKNOWN_ERROR_CODE;
	} catch {
		return UNKNOWN_ERROR_CODE;
	}
}

function extractErrorCode(body: unknown): string | null {
	if (typeof body !== 'object' || body === null || !('error' in body)) return null;
	const { error } = body;
	if (typeof error !== 'object' || error === null || !('code' in error)) return null;
	return typeof error.code === 'string' ? error.code : null;
}

function readRetryAfterSeconds(headers: Headers): number | null {
	const value = headers.get('Retry-After');
	if (value === null || !/^\d+$/.test(value.trim())) return null;
	return Number.parseInt(value, 10);
}
