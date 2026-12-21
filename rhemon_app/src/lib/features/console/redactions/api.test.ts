// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import {
	readArticleDryRun,
	readArticleResult,
	readProfileDryRun,
	readProfileResult,
	readStoredRedactionPage
} from './api.ts';
import {
	createArticleDryRun,
	createArticleResult,
	createProfileDryRun,
	createProfileResult,
	createRevisionPreview,
	DIGEST,
	FIRST_ID,
	HEAD_ID
} from './redaction-api.fixture.ts';
import { listResultEffects } from './result-effects.ts';
import { listStoredTargets } from './stored-targets.ts';

const ID = '01a29000-0000-7000-8000-00000000000a';

const storedBody = {
	id: ID,
	actor_id: null,
	category: 'copyright',
	case_reference: 'CASE-1',
	subject: { type: 'article', id: HEAD_ID },
	targets: { elements: [ID, HEAD_ID], revisions: 'all', summaries: [FIRST_ID] },
	affected: createArticleResult(ID).affected,
	replay_of: null,
	created_at: '2026-12-20T10:00:00Z',
	register: 'pending'
};

function without(body: Record<string, unknown>, field: string) {
	return Object.fromEntries(Object.entries(body).filter(([key]) => key !== field));
}

describe('reading a check', () => {
	it('reads every finding of an article check', () => {
		const check = readArticleDryRun(
			createArticleDryRun({
				revisions: [
					createRevisionPreview(FIRST_ID, {
						treatment: 'redacted',
						has_summary: true,
						redacts_summary: true,
						elements: [{ id: ID, digest: 'c' }]
					})
				],
				drafts: { drafts: 2, unparseable_drafts: 1 },
				renamed_elements: [{ revision_id: FIRST_ID, element_id: ID }],
				open_copies: { articles: [HEAD_ID], profiles: [ID] },
				same_slug_addresses: [ID],
				translations_to_review: [
					{ article_id: ID, source_revision_id: null, source_revision_selected: false }
				]
			})
		);
		expect(check).toEqual({
			kind: 'article',
			digest: DIGEST,
			revisions: [
				{
					id: FIRST_ID,
					createdAt: '2026-12-01T10:00:00Z',
					treatment: 'redacted',
					hasSummary: true,
					redactsSummary: true,
					elements: [{ id: ID, digest: 'c' }]
				}
			],
			headKeepsTarget: false,
			drafts: { drafts: 2, unparseable: 1 },
			mediaIds: [],
			impliedSources: [],
			renamedElements: [{ revisionId: FIRST_ID, elementId: ID }],
			openCopies: { articles: [HEAD_ID], profiles: [ID] },
			sameSlugAddresses: [ID],
			translationsToReview: [
				{ articleId: ID, sourceRevisionId: null, sourceRevisionSelected: false }
			]
		});
	});

	it.each(Object.keys(createArticleDryRun()))('rejects an article check without %s', (field) => {
		expect(readArticleDryRun(without(createArticleDryRun(), field))).toBeNull();
	});

	it.each(Object.keys(createProfileDryRun()))('rejects a profile check without %s', (field) => {
		expect(readProfileDryRun(without(createProfileDryRun(), field))).toBeNull();
	});

	it('rejects unknown treatments and malformed digests', () => {
		const unknown = [createRevisionPreview(FIRST_ID, { treatment: 'archived' })];
		expect(readArticleDryRun(createArticleDryRun({ revisions: unknown }))).toBeNull();
		expect(readArticleDryRun(createArticleDryRun({ dry_run_digest: 'A'.repeat(64) }))).toBeNull();
	});
});

describe('reading a result', () => {
	it.each(Object.keys(createArticleResult(ID)))('rejects an article result without %s', (field) => {
		expect(readArticleResult(without(createArticleResult(ID), field))).toBeNull();
	});

	it.each(Object.keys(createProfileResult(ID)))('rejects a profile result without %s', (field) => {
		expect(readProfileResult(without(createProfileResult(ID), field))).toBeNull();
	});

	it('names what happened', () => {
		const article = readArticleResult(createArticleResult(ID, { removed_media_ids: [HEAD_ID] }));
		const profile = readProfileResult(createProfileResult(ID));
		expect(article && listResultEffects(article)).toEqual([
			'2 versions cleaned',
			'1 version with new internal identifiers',
			'1 image removed'
		]);
		expect(profile && listResultEffects(profile)).toEqual([
			'Content removed from the profile page',
			'Biography cleared'
		]);
	});
});

describe('reading stored removals', () => {
	it('reads a page', () => {
		const page = readStoredRedactionPage({ redactions: [storedBody], next_before: ID });
		expect(page?.nextBefore).toBe(ID);
		expect(page?.redactions[0]).toMatchObject({
			caseReference: 'CASE-1',
			register: 'pending',
			actorId: null,
			subject: { type: 'article', id: HEAD_ID }
		});
		expect(page && listStoredTargets(page.redactions[0])).toEqual([
			'2 parts of the content',
			'1 summary'
		]);
	});

	it.each(Object.keys(storedBody))('rejects a page with an entry without %s', (field) => {
		const redactions = [without(storedBody, field)];
		expect(readStoredRedactionPage({ redactions, next_before: null })).toBeNull();
	});

	it('names removed profile parts', () => {
		const page = readStoredRedactionPage({
			redactions: [
				{
					...storedBody,
					subject: { type: 'profile', id: ID },
					targets: { elements: 'all', biography: true, withdraw_document: false }
				}
			],
			next_before: null
		});
		expect(page && listStoredTargets(page.redactions[0])).toEqual([
			'The whole content of the profile page',
			'Biography'
		]);
	});
});
