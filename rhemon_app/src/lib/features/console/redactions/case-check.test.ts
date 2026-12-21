// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import {
	checkRedactionCase,
	countPendingRegisterEntries,
	hasWorkLeft,
	readRedactionCaseCheck
} from './case-check.ts';
import { describeCaseCheckFailure } from './failures.ts';
import { createCheckBody } from './redaction-api.fixture.ts';

const ARTICLE_ID = '0198f2d0-0000-7000-8000-000000000010';
const REVISION_ID = '0198f2d0-0000-7000-8000-000000000011';
const ELEMENT_ID = '0198f2d0-0000-7000-8000-000000000012';

afterEach(() => vi.unstubAllGlobals());

describe('reading a case check', () => {
	it('reads every list of the contract', () => {
		const check = readRedactionCaseCheck(
			createCheckBody({
				article_hits: [
					{ article_id: ARTICLE_ID, revision_id: REVISION_ID, element_ids: [ELEMENT_ID] }
				],
				profile_hits: [{ profile_id: ARTICLE_ID, element_id: ELEMENT_ID }],
				renamed_hits: [
					{ article_id: ARTICLE_ID, revision_id: REVISION_ID, element_id: ELEMENT_ID }
				],
				translations: [{ article_id: ARTICLE_ID, source_revision_id: null }],
				left_in_place: [
					{ redaction_id: ELEMENT_ID, revision_id: REVISION_ID, treatment: 'remapped' }
				],
				register_entries: [{ kind: 'media_removal', id: ELEMENT_ID, register: 'pending' }]
			})
		);
		expect(check).toEqual({
			caseReference: 'CASE-7',
			articleHits: [{ articleId: ARTICLE_ID, revisionId: REVISION_ID, elementIds: [ELEMENT_ID] }],
			articleHitsTruncated: false,
			profileHits: [{ profileId: ARTICLE_ID, elementId: ELEMENT_ID }],
			renamedHits: [{ articleId: ARTICLE_ID, revisionId: REVISION_ID, elementId: ELEMENT_ID }],
			translations: [{ articleId: ARTICLE_ID, sourceRevisionId: null }],
			leftInPlace: [{ redactionId: ELEMENT_ID, revisionId: REVISION_ID, treatment: 'remapped' }],
			registerEntries: [{ kind: 'media_removal', id: ELEMENT_ID, register: 'pending' }]
		});
	});

	it.each([
		['a missing list', { translations: undefined }],
		[
			'an unknown treatment',
			{ left_in_place: [{ redaction_id: 'a', revision_id: 'b', treatment: 'x' }] }
		],
		[
			'an unknown register state',
			{ register_entries: [{ kind: 'redaction', id: 'a', register: 'x' }] }
		],
		['a missing truncation flag', { article_hits_truncated: undefined }]
	])('rejects %s', (_, overrides) => {
		expect(readRedactionCaseCheck(createCheckBody(overrides))).toBeNull();
	});
});

describe('judging a case check', () => {
	it('finds nothing left only when every list that needs review is empty', () => {
		expect(hasWorkLeft(readRedactionCaseCheck(createCheckBody())!)).toBe(false);
		const withOnly = (overrides: Record<string, unknown>) =>
			hasWorkLeft(readRedactionCaseCheck(createCheckBody(overrides))!);
		expect(withOnly({ article_hits_truncated: true })).toBe(true);
		expect(withOnly({ translations: [{ article_id: ARTICLE_ID, source_revision_id: null }] })).toBe(
			true
		);
		expect(
			withOnly({
				left_in_place: [
					{ redaction_id: ELEMENT_ID, revision_id: REVISION_ID, treatment: 'unchanged' }
				]
			})
		).toBe(false);
	});

	it('counts the register entries that are still pending', () => {
		const check = readRedactionCaseCheck(
			createCheckBody({
				register_entries: [
					{ kind: 'redaction', id: ARTICLE_ID, register: 'written' },
					{ kind: 'redaction', id: ELEMENT_ID, register: 'pending' }
				]
			})
		)!;
		expect(countPendingRegisterEntries(check)).toBe(1);
	});
});

describe('checking a case', () => {
	it('asks for the encoded case reference', async () => {
		const fetch = vi.fn(() => Promise.resolve(Response.json(createCheckBody())));
		vi.stubGlobal('fetch', fetch);
		expect(await checkRedactionCase('CASE.7_a-b')).toMatchObject({ ok: true });
		expect((fetch.mock.calls[0] as unknown[])[0]).toBe('/api/v1/redactions/cases/CASE.7_a-b/check');
	});

	it('explains what each failure means', () => {
		const failure = (status: number, code: string, retryAfterSeconds: number | null = null) =>
			({ kind: 'error', status, code, retryAfterSeconds }) as const;
		expect(describeCaseCheckFailure(failure(404, 'not_found'))).toContain('No removal');
		expect(describeCaseCheckFailure(failure(503, 'service_busy', 30))).toContain('in 30 seconds');
		expect(describeCaseCheckFailure({ kind: 'unreachable' })).toContain('may still be running');
		expect(describeCaseCheckFailure(failure(403, 'permission_denied'))).toContain('permission');
	});
});
