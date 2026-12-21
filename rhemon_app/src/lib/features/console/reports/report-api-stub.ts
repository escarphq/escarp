// SPDX-License-Identifier: AGPL-3.0-only

import { vi } from 'vitest';
import { ARTICLE_ID, createCaseBody, createEventBody } from './test-fixtures.ts';

export const CSRF_TOKEN = 'a'.repeat(64);
export const REFERENCE = '2026-000042';

const NEXT_STATUS: Record<string, Record<string, string>> = {
	acknowledged: { received: 'acknowledged' },
	assessment: { acknowledged: 'in_review', in_review: 'in_review' },
	decided: { in_review: 'decided' },
	closed: { decided: 'closed' },
	reopened: { closed: 'in_review' },
	reporter_informed: { decided: 'decided' },
	authors_informed: { decided: 'decided' }
};

interface StubOptions {
	permissions?: string[];
	cases?: Record<string, unknown>[];
	nextCursor?: string | null;
	secondPage?: Record<string, unknown>[];
	listFailure?: { status: number; code: string };
	caseFile?: Record<string, unknown> | null;
	status?: string;
	caseOverrides?: Record<string, unknown>;
	handlers?: Record<string, unknown>[] | 'failure';
}

export interface RecordedRequest {
	method: string;
	path: string;
	body: Record<string, unknown> | null;
}

function respondError(status: number, code: string, details?: Record<string, unknown>) {
	return Response.json({ error: { code, message: '', details } }, { status });
}

export function createReportApiStub(options: StubOptions = {}) {
	const requests: RecordedRequest[] = [];
	const events = [createEventBody()];
	let caseBody = createCaseBody({
		status: options.status ?? 'received',
		affected: { articles: [ARTICLE_ID] },
		...options.caseOverrides
	});
	let caseFile: Record<string, unknown> | null =
		options.caseFile === undefined
			? {
					target_url: 'https://rhemon.example/articles/en/granite',
					description: 'The second paragraph is copied.\nSee the source.',
					contact_email: 'reporter@example.org'
				}
			: options.caseFile;
	let listFailure = options.listFailure;

	function handle(input: RequestInfo | URL, init?: RequestInit): Response {
		const url = new URL(
			input instanceof Request ? input.url : input.toString(),
			'https://rhemon.example'
		);
		const method = init?.method ?? 'GET';
		const body =
			typeof init?.body === 'string' ? (JSON.parse(init.body) as Record<string, unknown>) : null;
		const path = `${url.pathname}${url.search}`;
		requests.push({ method, path, body });

		if (url.pathname === '/api/v1/account/permissions') {
			return Response.json({
				roles: [{ id: ARTICLE_ID, name: 'Reviewer' }],
				permissions: options.permissions ?? ['reports.manage']
			});
		}
		if (url.pathname === '/api/v1/auth/session') {
			return Response.json({ csrf_token: CSRF_TOKEN });
		}
		if (url.pathname === '/api/v1/account') {
			return Response.json({
				account: { id: ARTICLE_ID, username: 'ada', display_name: 'Ada', default_avatar_color: 1 }
			});
		}
		if (url.pathname === '/api/v1/identities') {
			if (options.handlers === 'failure') return respondError(500, 'internal_error');
			return Response.json({ identities: options.handlers ?? [] });
		}
		if (url.pathname === '/api/v1/reports') {
			if (listFailure) return respondError(listFailure.status, listFailure.code);
			const cursor = url.searchParams.get('cursor');
			if (cursor && options.secondPage) {
				return Response.json({ cases: options.secondPage, next_cursor: null });
			}
			return Response.json({
				cases: options.cases ?? [caseBody],
				next_cursor: options.nextCursor ?? null
			});
		}
		if (url.pathname === `/api/v1/reports/${REFERENCE}`) {
			return Response.json({ case: caseBody, case_file: caseFile, events });
		}
		if (url.pathname === `/api/v1/reports/${REFERENCE}/events` && method === 'POST') {
			return recordEvent(body ?? {}, init);
		}
		if (url.pathname === `/api/v1/reports/${REFERENCE}/case-file` && method === 'DELETE') {
			caseFile = null;
			caseBody = { ...caseBody, case_file_deleted_at: '2026-12-22T08:00:00Z' };
			events.push(
				createEventBody({
					id: `0198f2d0-0000-7000-8000-0000000001${events.length}`,
					kind: 'case_file_deleted',
					actor_username: 'ada',
					status_after: caseBody.status
				})
			);
			return new Response(null, { status: 204 });
		}
		return respondError(404, 'not_found');
	}

	function recordEvent(body: Record<string, unknown>, init?: RequestInit): Response {
		const headers = new Headers(init?.headers);
		if (headers.get('X-CSRF-Token') !== CSRF_TOKEN) return respondError(403, 'csrf_token_invalid');
		const kind = String(body.kind);
		const current = String(caseBody.status);
		const next =
			kind === 'note'
				? current
				: kind === 'urgency_set' || kind === 'assigned'
					? current === 'closed'
						? undefined
						: current
					: NEXT_STATUS[kind]?.[current];
		if (next === undefined) return respondError(409, 'invalid_case_transition');
		if (body.assigned_to === 'nobody') return respondError(400, 'invalid_assignee');
		const stamps: Record<string, string> = {
			acknowledged: 'acknowledged_at',
			assessment: 'assessed_at',
			decided: 'decided_at',
			closed: 'closed_at'
		};
		caseBody = {
			...caseBody,
			status: next,
			...(stamps[kind] ? { [stamps[kind]]: '2026-12-21T09:00:00Z' } : {}),
			...(typeof body.urgency === 'string' ? { urgency: body.urgency } : {}),
			...(typeof body.decision === 'string' ? { decision: body.decision } : {}),
			...(kind === 'reopened' ? { decision: null, closed_at: null } : {}),
			...(typeof body.assigned_to === 'string'
				? { assigned_username: body.assigned_to, assigned_to: ARTICLE_ID }
				: {})
		};
		if (body.affected) caseBody = { ...caseBody, affected: body.affected };
		const event = createEventBody({
			id: `0198f2d0-0000-7000-8000-0000000002${events.length}`,
			kind,
			actor_username: 'ada',
			status_after: next,
			has_note: typeof body.note === 'string',
			note: body.note ?? null,
			created_at: '2026-12-21T09:00:00Z'
		});
		events.push(event);
		return Response.json({ case: caseBody, event }, { status: 201 });
	}

	vi.stubGlobal('fetch', (input: RequestInfo | URL, init?: RequestInit) =>
		Promise.resolve(handle(input, init))
	);

	return {
		requests,
		clearListFailure() {
			listFailure = undefined;
		},
		changeStatusElsewhere(status: string) {
			caseBody = { ...caseBody, status };
		},
		writes: () => requests.filter((request) => request.method !== 'GET'),
		eventKinds: () =>
			requests
				.filter((request) => request.path.endsWith('/events'))
				.map((request) => request.body?.kind)
	};
}
