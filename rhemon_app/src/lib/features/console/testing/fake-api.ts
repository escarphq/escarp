// SPDX-License-Identifier: AGPL-3.0-only

import { vi } from 'vitest';

export interface ApiCall {
	method: string;
	path: string;
	csrfToken: string | null;
	body: unknown;
}

export type ApiAnswer = (call: ApiCall) => Response;

export const OWN_ACCOUNT_ID = '0198f2d0-0000-7000-8000-000000000030';
export const CSRF_TOKEN = 'token-1';

const DEFAULT_ANSWERS: Record<string, ApiAnswer> = {
	'GET /api/v1/account': () =>
		Response.json({
			account: { id: OWN_ACCOUNT_ID, username: 'ada', display_name: 'Ada', default_avatar_color: 1 }
		}),
	'GET /api/v1/auth/session': () => Response.json({ csrf_token: CSRF_TOKEN })
};

export function answerError(status: number, code: string, details?: Record<string, unknown>) {
	return Response.json({ error: { code, message: '', details } }, { status });
}

export function answerPermissions(permissions: readonly string[]): ApiAnswer {
	return () => Response.json({ roles: [{ id: OWN_ACCOUNT_ID, name: 'Steward' }], permissions });
}

export function installFakeApi(answers: Record<string, ApiAnswer>): ApiCall[] {
	const calls: ApiCall[] = [];
	const known = { ...DEFAULT_ANSWERS, ...answers };
	vi.stubGlobal('fetch', (input: RequestInfo | URL, init?: RequestInit) => {
		const path = input instanceof Request ? input.url : String(input);
		const method = init?.method ?? 'GET';
		const call: ApiCall = {
			method,
			path,
			csrfToken: new Headers(init?.headers).get('X-CSRF-Token'),
			body: typeof init?.body === 'string' ? (JSON.parse(init.body) as unknown) : undefined
		};
		calls.push(call);
		const answer = known[`${method} ${path}`] ?? known[`${method} ${path.split('?')[0]}`];
		return Promise.resolve(answer ? answer(call) : answerError(404, 'not_found'));
	});
	return calls;
}

export function listWrites(calls: readonly ApiCall[]): ApiCall[] {
	return calls.filter(({ method }) => method !== 'GET');
}
