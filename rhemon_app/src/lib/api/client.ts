// SPDX-License-Identifier: AGPL-3.0-only

import { browser } from '$app/env';

export type ApiFailure =
	| {
			kind: 'error';
			status: number;
			code: string;
			retryAfterSeconds: number | null;
			details?: Readonly<Record<string, unknown>>;
	  }
	| { kind: 'unreachable' };

export type ApiResult = { ok: true; body: unknown } | { ok: false; failure: ApiFailure };

export type ApiOutcome<T> = { ok: true; value: T } | { ok: false; failure: ApiFailure };

export type ApiPath = `/api/v1/${string}`;

type ApiMethod = 'GET' | 'POST' | 'PUT' | 'PATCH' | 'DELETE';

export type ApiFetch = typeof fetch;

interface ApiRequest {
	method: ApiMethod;
	payload?: unknown;
	headers?: Record<string, string>;
	fetch?: ApiFetch;
	cache?: RequestCache;
	credentials?: RequestCredentials;
	signal?: AbortSignal;
}

const UNKNOWN_ERROR_CODE = 'unknown';

export const UNEXPECTED_RESPONSE: ApiFailure = {
	kind: 'error',
	status: 200,
	code: 'unexpected_response',
	retryAfterSeconds: null
};

export function getApiJson(path: ApiPath, signal?: AbortSignal): Promise<ApiResult> {
	return sendApiRequest(path, { method: 'GET', signal });
}

export function loadPublicApiJson(
	fetch: ApiFetch,
	path: ApiPath,
	signal?: AbortSignal,
	cache: RequestCache = 'default'
): Promise<ApiResult> {
	return sendApiRequest(path, {
		method: 'GET',
		fetch,
		cache,
		credentials: selectReadCredentials(),
		signal
	});
}

export function loadPrivateApiJson(fetch: ApiFetch, path: ApiPath): Promise<ApiResult> {
	return sendApiRequest(path, { method: 'GET', fetch });
}

export function selectReadCredentials(): RequestCredentials {
	return browser && document.documentElement.dataset.instanceAccess !== 'public'
		? 'same-origin'
		: 'omit';
}

export function postApiJson(
	path: ApiPath,
	payload?: unknown,
	headers?: Record<string, string>
): Promise<ApiResult> {
	return sendApiRequest(path, { method: 'POST', payload, headers });
}

export function sendApiJson(
	method: Exclude<ApiMethod, 'GET'>,
	path: ApiPath,
	payload?: unknown,
	headers?: Record<string, string>,
	signal?: AbortSignal
): Promise<ApiResult> {
	return sendApiRequest(path, { method, payload, headers, signal });
}

async function sendApiRequest(path: ApiPath, request: ApiRequest): Promise<ApiResult> {
	const headers: Record<string, string> = { Accept: 'application/json', ...request.headers };
	if (request.payload !== undefined) headers['Content-Type'] = 'application/json';

	const send = request.fetch ?? fetch;
	let response: Response;
	try {
		response = await send(path, {
			method: request.method,
			headers,
			body: request.payload === undefined ? undefined : JSON.stringify(request.payload),
			cache: request.cache ?? 'no-store',
			credentials: request.credentials ?? 'same-origin',
			signal: request.signal
		});
	} catch {
		return { ok: false, failure: { kind: 'unreachable' } };
	}

	if (response.ok) return { ok: true, body: await readBody(response) };

	return {
		ok: false,
		failure: describeErrorResponse(
			response.status,
			await readBody(response),
			response.headers.get('Retry-After')
		)
	};
}

export function describeErrorResponse(
	status: number,
	body: unknown,
	retryAfter: string | null
): ApiFailure {
	const error = readError(body);
	return {
		kind: 'error',
		status,
		code: typeof error?.code === 'string' ? error.code : UNKNOWN_ERROR_CODE,
		retryAfterSeconds: readRetryAfterSeconds(retryAfter),
		details: isRecord(error?.details) ? error.details : undefined
	};
}

export function interpretResult<T>(
	result: ApiResult,
	read: (body: unknown) => T | null
): ApiOutcome<T> {
	if (!result.ok) return result;
	const value = read(result.body);
	return value === null ? { ok: false, failure: UNEXPECTED_RESPONSE } : { ok: true, value };
}

export function readAll<T>(value: unknown, read: (entry: unknown) => T | null): T[] | null {
	if (!Array.isArray(value)) return null;
	const entries = value.map(read);
	return entries.includes(null) ? null : (entries as T[]);
}

export async function readBody(response: Response): Promise<unknown> {
	if (!response.headers.get('Content-Type')?.includes('application/json')) return null;
	try {
		return (await response.json()) as unknown;
	} catch {
		return null;
	}
}

function readError(body: unknown): Record<string, unknown> | undefined {
	return isRecord(body) && isRecord(body.error) ? body.error : undefined;
}

function readRetryAfterSeconds(value: string | null): number | null {
	if (value === null || !/^\d+$/.test(value.trim())) return null;
	return Number.parseInt(value, 10);
}

export function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === 'object' && value !== null;
}
