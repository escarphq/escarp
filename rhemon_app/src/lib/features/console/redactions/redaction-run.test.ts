// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it, vi } from 'vitest';
import type { ApiFailure } from '#lib/api/client.ts';
import type { SendOutcome } from './api.ts';
import { describeRedactionFailure } from './failures.ts';
import {
	createArticleDryRun,
	createArticleResult,
	DIGEST,
	OTHER_DIGEST
} from './redaction-api.fixture.ts';
import { RedactionRun } from './redaction-run.svelte.ts';
import type { ArticleRedactionRequest } from './request.ts';

const ARTICLE_ID = '01a29000-0000-7000-8000-00000000000b';
const ELEMENT_ID = '01a29000-0000-7000-8000-00000000000c';

function createRequest(caseReference = 'CASE-7'): ArticleRedactionRequest {
	return {
		kind: 'article',
		articleId: ARTICLE_ID,
		category: 'privacy',
		caseReference,
		targets: {
			revisions: 'all',
			elements: [ELEMENT_ID],
			summaries: [],
			addresses: [],
			addressChangeReasons: [],
			media: []
		}
	};
}

function fail(status: number, code: string): SendOutcome {
	const failure: ApiFailure = { kind: 'error', status, code, retryAfterSeconds: 30 };
	return { ok: false, failure, sent: true };
}

function succeed(body: unknown): SendOutcome {
	return { ok: true, body };
}

const UNREACHABLE: SendOutcome = { ok: false, failure: { kind: 'unreachable' }, sent: true };

function createRun(...outcomes: SendOutcome[]) {
	const send = vi.fn<(payload: Record<string, unknown>) => Promise<SendOutcome>>();
	for (const outcome of outcomes) send.mockResolvedValueOnce(outcome);
	let created = 0;
	const run = new RedactionRun({
		send,
		createId: () => {
			created += 1;
			return `id-${created}`;
		}
	});
	return { run, listPayloads: () => send.mock.calls.map(([payload]) => payload) };
}

const prepare = () => Promise.resolve({ ok: true as const, value: createRequest() });

describe('a permanent removal', () => {
	it('never executes without a check', async () => {
		const { run, listPayloads } = createRun(succeed(createArticleResult('id-1')));
		await run.execute();
		expect(listPayloads()).toEqual([]);
		expect(run.status).toBe('idle');
	});

	it('executes exactly the checked request with its digest and id', async () => {
		const { run, listPayloads } = createRun(
			succeed(createArticleDryRun()),
			succeed(createArticleResult('id-1'))
		);
		await run.check(prepare);
		expect(run.status).toBe('checked');
		await run.execute();
		const [checked, executed] = listPayloads();
		expect(checked).toMatchObject({ id: 'id-1', dry_run: true });
		expect(executed).toEqual({
			...checked,
			dry_run: false,
			confirm_irreversible: true,
			dry_run_digest: DIGEST
		});
		expect(run.status).toBe('done');
		await run.execute();
		expect(listPayloads()).toHaveLength(2);
	});

	it('cannot be started again while it is running', async () => {
		const { run, listPayloads } = createRun(
			succeed(createArticleDryRun()),
			succeed(createArticleResult('id-1'))
		);
		await run.check(prepare);
		await Promise.all([run.execute(), run.execute()]);
		expect(listPayloads()).toHaveLength(2);
	});

	it('repeats the same request after an unknown result', async () => {
		const { run, listPayloads } = createRun(
			succeed(createArticleDryRun()),
			UNREACHABLE,
			succeed(createArticleResult('id-1'))
		);
		await run.check(prepare);
		await run.execute();
		expect(run.uncertain).toBe(true);
		expect(run.locked).toBe(true);
		run.discard();
		await run.check(prepare);
		expect(run.status).toBe('checked');
		await run.execute();
		const [, first, second] = listPayloads();
		expect(listPayloads()).toHaveLength(3);
		expect(second).toEqual(first);
		expect(run.status).toBe('done');
		expect(run.uncertain).toBe(false);
	});

	it.each([fail(500, 'internal_error'), fail(502, 'unknown'), succeed({ id: 'id-1' })])(
		'treats an unclear answer as an unknown result (%#)',
		async (outcome) => {
			const { run } = createRun(succeed(createArticleDryRun()), outcome);
			await run.check(prepare);
			await run.execute();
			expect(run.uncertain).toBe(true);
			expect(run.status).toBe('checked');
		}
	);

	it('stays unknown when the repeated request is only rejected as busy', async () => {
		const { run } = createRun(
			succeed(createArticleDryRun()),
			UNREACHABLE,
			fail(503, 'service_busy')
		);
		await run.check(prepare);
		await run.execute();
		await run.execute();
		expect(run.uncertain).toBe(true);
	});

	it.each([
		[403, 'permission_denied'],
		[503, 'service_busy'],
		[503, 'redaction_register_unavailable']
	])('knows that nothing happened after %i %s', async (status, code) => {
		const { run } = createRun(succeed(createArticleDryRun()), fail(status, code));
		await run.check(prepare);
		await run.execute();
		expect(run.uncertain).toBe(false);
		expect(run.status).toBe('checked');
		expect(run.problem).not.toBeNull();
	});

	it('does not count a missing session as a sent removal', async () => {
		const { run } = createRun(succeed(createArticleDryRun()), {
			ok: false,
			failure: { kind: 'unreachable' },
			sent: false
		});
		await run.check(prepare);
		await run.execute();
		expect(run.uncertain).toBe(false);
	});

	it('leads back to a new check when the content changed', async () => {
		const { run, listPayloads } = createRun(
			succeed(createArticleDryRun()),
			fail(409, 'redaction_changed'),
			succeed(createArticleDryRun({ dry_run_digest: OTHER_DIGEST })),
			succeed(createArticleResult('id-1'))
		);
		await run.check(prepare);
		await run.execute();
		expect(run.status).toBe('checked');
		expect(run.notice).toContain('changed after the check');
		expect(run.checked?.effect.digest).toBe(OTHER_DIGEST);
		await run.execute();
		expect(listPayloads().at(-1)).toMatchObject({ id: 'id-1', dry_run_digest: OTHER_DIGEST });
	});

	it('uses a new id after an id conflict', async () => {
		const { run, listPayloads } = createRun(
			succeed(createArticleDryRun()),
			fail(409, 'redaction_id_conflict'),
			succeed(createArticleDryRun())
		);
		await run.check(prepare);
		await run.execute();
		expect(listPayloads().map(({ id, dry_run: dryRun }) => [id, dryRun])).toEqual([
			['id-1', true],
			['id-1', false],
			['id-2', true]
		]);
		expect(run.status).toBe('checked');
	});

	it('keeps the id for the same request and changes it with the request', async () => {
		const { run, listPayloads } = createRun(
			succeed(createArticleDryRun()),
			succeed(createArticleDryRun()),
			succeed(createArticleDryRun())
		);
		await run.check(prepare);
		await run.check(prepare);
		await run.check(() => Promise.resolve({ ok: true, value: createRequest('CASE-8') }));
		expect(listPayloads().map(({ id }) => id)).toEqual(['id-1', 'id-1', 'id-2']);
	});

	it('offers no execution after a failed or unreadable check', async () => {
		const { run, listPayloads } = createRun(
			fail(409, 'redaction_requires_edit'),
			succeed({ dry_run_digest: DIGEST })
		);
		await run.check(prepare);
		expect(run.problem?.next).toBe('content');
		await run.execute();
		await run.check(prepare);
		expect(run.checked).toBeNull();
		await run.execute();
		expect(listPayloads().every(({ dry_run: dryRun }) => dryRun === true)).toBe(true);
	});

	it('ignores the answer to a discarded check', async () => {
		const { run } = createRun(succeed(createArticleDryRun()));
		const check = run.check(prepare);
		run.discard();
		await check;
		expect(run.checked).toBeNull();
		expect(run.status).toBe('idle');
	});
});

describe('explaining refusals', () => {
	it.each([
		['redaction_changed', 'check', /changed after the check/],
		['redaction_id_conflict', 'check', /new identifier/],
		['confirmation_required', 'check', /confirm it again/],
		['redaction_requires_edit', 'content', /Edit the article first/],
		['redaction_target_not_found', 'content', /not found in the chosen versions/],
		['redaction_too_large', 'content', /too large/],
		['invalid_redaction', 'content', /did not accept this selection/],
		['not_found', 'content', /no longer exists/],
		['unsupported_document', 'content', /cannot read/],
		['redaction_register_unavailable', 'retry', /takedown register/],
		['service_busy', 'retry', /busy/],
		['permission_denied', 'content', /permission/],
		['unauthenticated', 'retry', /Sign in again/],
		['csrf_token_invalid', 'retry', /Sign in again/]
	])('explains %s and the next step', (code, next, message) => {
		const problem = describeRedactionFailure({
			kind: 'error',
			status: 400,
			code,
			retryAfterSeconds: 30
		});
		expect(problem.next).toBe(next);
		expect(problem.message).toMatch(message);
	});

	it('explains unknown and network errors', () => {
		const unknown: ApiFailure = { kind: 'error', status: 500, code: 'x', retryAfterSeconds: null };
		expect(describeRedactionFailure(unknown).message).not.toBe('');
		expect(describeRedactionFailure({ kind: 'unreachable' }).next).toBe('retry');
	});
});
