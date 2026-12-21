// SPDX-License-Identifier: AGPL-3.0-only

import { sendApiJson, type ApiPath, type ApiResult } from '#lib/api/client.ts';
import { CSRF_TOKEN_HEADER, loadCsrfToken } from '#lib/features/auth/api.ts';

const REQUEST_TIMEOUT_MS = 30_000;

export async function sendConsoleChange(
	method: 'POST' | 'PUT' | 'PATCH' | 'DELETE',
	path: ApiPath,
	payload?: unknown
): Promise<ApiResult> {
	const csrfToken = await loadCsrfToken(AbortSignal.timeout(REQUEST_TIMEOUT_MS));
	if (!csrfToken.ok) return csrfToken;
	return sendApiJson(
		method,
		path,
		payload,
		{ [CSRF_TOKEN_HEADER]: csrfToken.token },
		AbortSignal.timeout(REQUEST_TIMEOUT_MS)
	);
}
