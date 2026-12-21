// SPDX-License-Identifier: AGPL-3.0-only

import { vi } from 'vitest';

export const ACCOUNT_ID = '0198f2d0-0000-7000-8000-000000000030';
export const CSRF_TOKEN = 'csrf-token-value';

export interface ApiCall {
	method: string;
	path: string;
	body: Record<string, unknown> | null;
	csrfToken: string | null;
}

export type ApiAnswer = (call: ApiCall) => Response;

export function refuse(status: number, code: string): Response {
	return Response.json({ error: { code, message: '' } }, { status });
}

function readCall(input: RequestInfo | URL, init?: RequestInit): ApiCall {
	return {
		method: init?.method ?? 'GET',
		path: input instanceof Request ? input.url : String(input),
		body:
			typeof init?.body === 'string' ? (JSON.parse(init.body) as Record<string, unknown>) : null,
		csrfToken: new Headers(init?.headers).get('X-CSRF-Token')
	};
}

export function serveConsoleApi(
	permissions: readonly string[],
	answers: Readonly<Record<string, ApiAnswer>>
): ApiCall[] {
	const calls: ApiCall[] = [];
	const common: Record<string, ApiAnswer> = {
		'/api/v1/account/permissions': () =>
			Response.json({ roles: [{ id: ACCOUNT_ID, name: 'Reviewer' }], permissions }),
		'/api/v1/auth/session': () => Response.json({ csrf_token: CSRF_TOKEN }),
		'/api/v1/media/resolve': () => Response.json({ media: [] }),
		'/api/v1/account': () =>
			Response.json({
				account: { id: ACCOUNT_ID, username: 'ada', display_name: 'Ada', default_avatar_color: 1 }
			})
	};
	vi.stubGlobal('fetch', (input: RequestInfo | URL, init?: RequestInit) => {
		const call = readCall(input, init);
		calls.push(call);
		const answer = Object.entries({ ...answers, ...common }).find(([prefix]) =>
			call.path.startsWith(prefix)
		);
		return Promise.resolve(answer ? answer[1](call) : refuse(404, 'not_found'));
	});
	return calls;
}
