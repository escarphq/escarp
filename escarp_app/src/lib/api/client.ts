// SPDX-License-Identifier: AGPL-3.0-only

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

export function getApiJson(path: ApiPath, signal?: AbortSignal): Promise<ApiResult> {
	return sendApiRequest(path, { method: 'GET', signal });
}

export function loadPublicApiJson(
	fetch: ApiFetch,
	path: ApiPath,
	signal?: AbortSignal,
	cache: RequestCache = 'default'
): Promise<ApiResult> {
	return sendApiRequest(path, { method: 'GET', fetch, cache, credentials: 'omit', signal });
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

	const error = readError(await readBody(response));
	return {
		ok: false,
		failure: {
			kind: 'error',
			status: response.status,
			code: typeof error?.code === 'string' ? error.code : UNKNOWN_ERROR_CODE,
			retryAfterSeconds: readRetryAfterSeconds(response.headers),
			details: isRecord(error?.details) ? error.details : undefined
		}
	};
}

async function readBody(response: Response): Promise<unknown> {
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

function readRetryAfterSeconds(headers: Headers): number | null {
	const value = headers.get('Retry-After');
	if (value === null || !/^\d+$/.test(value.trim())) return null;
	return Number.parseInt(value, 10);
}

export function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === 'object' && value !== null;
}
