// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import {
	buildDryRunPayload,
	buildExecutionPayload,
	exceedsArticleLimits,
	hasArticleTargets,
	hasProfileTargets,
	isCaseReference,
	type ArticleTargets,
	type ProfileTargets
} from './request.ts';

const ID = '0198f2d0-0000-7000-8000-000000000001';
const ARTICLE_ID = '0198f2d0-0000-7000-8000-000000000002';
const TARGET_ID = '0198f2d0-0000-7000-8000-000000000003';
const REVISION_ID = '0198f2d0-0000-7000-8000-000000000004';
const DIGEST = 'a'.repeat(64);

const NO_ARTICLE_TARGETS: ArticleTargets = {
	revisions: [],
	elements: null,
	summaries: [],
	addresses: [],
	addressChangeReasons: [],
	media: []
};
const NO_PROFILE_TARGETS: ProfileTargets = {
	biography: false,
	displayName: false,
	elements: null,
	withdrawDocument: false
};

function createArticleRequest(targets: Partial<ArticleTargets>) {
	return {
		kind: 'article' as const,
		articleId: ARTICLE_ID,
		category: 'privacy' as const,
		caseReference: 'CASE-7',
		targets: { ...NO_ARTICLE_TARGETS, ...targets }
	};
}

function createProfileRequest(targets: Partial<ProfileTargets>) {
	return {
		kind: 'profile' as const,
		username: 'ada',
		category: 'personality_rights' as const,
		caseReference: 'CASE-8',
		targets: { ...NO_PROFILE_TARGETS, ...targets }
	};
}

describe('article removals', () => {
	it.each<[string, Partial<ArticleTargets>, Record<string, unknown>]>([
		[
			'elements in chosen versions',
			{ elements: [TARGET_ID], revisions: [REVISION_ID] },
			{ elements: [TARGET_ID], revisions: [REVISION_ID] }
		],
		[
			'elements in every earlier version',
			{ elements: [TARGET_ID], revisions: 'all' },
			{ elements: [TARGET_ID], revisions: 'all' }
		],
		[
			'whole versions',
			{ elements: 'all', revisions: [REVISION_ID] },
			{ elements: 'all', revisions: [REVISION_ID] }
		],
		['summaries', { summaries: [REVISION_ID] }, { summaries: [REVISION_ID] }],
		['addresses', { addresses: [TARGET_ID] }, { addresses: [TARGET_ID] }],
		[
			'reasons of address changes',
			{ addressChangeReasons: [TARGET_ID] },
			{ address_change_reasons: [TARGET_ID] }
		],
		['media', { media: [TARGET_ID] }, { media: [TARGET_ID] }]
	])('sends %s with the fields of the API', (_, targets, expected) => {
		expect(buildDryRunPayload(createArticleRequest(targets), ID)).toEqual({
			id: ID,
			category: 'privacy',
			case_reference: 'CASE-7',
			dry_run: true,
			subject: { type: 'article', id: ARTICLE_ID },
			targets: expected
		});
	});

	it('never sends versions without elements', () => {
		const payload = buildDryRunPayload(
			createArticleRequest({ revisions: 'all', summaries: [REVISION_ID] }),
			ID
		);
		expect(payload.targets).toEqual({ summaries: [REVISION_ID] });
	});

	it('repeats the checked request with the digest and the confirmation', () => {
		const request = createArticleRequest({ elements: [TARGET_ID], revisions: 'all' });
		const checked = buildDryRunPayload(request, ID);
		expect(buildExecutionPayload(request, ID, DIGEST)).toEqual({
			...checked,
			dry_run: false,
			confirm_irreversible: true,
			dry_run_digest: DIGEST
		});
		expect(checked).not.toHaveProperty('confirm_irreversible');
		expect(checked).not.toHaveProperty('dry_run_digest');
	});

	it('knows the limits of the API', () => {
		const ids = Array.from({ length: 101 }, (_, index) => String(index));
		expect(hasArticleTargets(NO_ARTICLE_TARGETS)).toBe(false);
		expect(exceedsArticleLimits({ ...NO_ARTICLE_TARGETS, elements: ids })).toBe(true);
		expect(exceedsArticleLimits({ ...NO_ARTICLE_TARGETS, elements: ids.slice(1) })).toBe(false);
		expect(exceedsArticleLimits({ ...NO_ARTICLE_TARGETS, media: ids })).toBe(true);
		expect(exceedsArticleLimits({ ...NO_ARTICLE_TARGETS, summaries: ids })).toBe(false);
	});
});

describe('profile removals', () => {
	it.each<[string, Partial<ProfileTargets>, Record<string, unknown>]>([
		['the biography', { biography: true }, { biography: true }],
		['the display name', { displayName: true }, { display_name: true }],
		['chosen elements', { elements: [TARGET_ID] }, { elements: [TARGET_ID] }],
		['the whole page', { elements: 'all' }, { elements: 'all' }],
		['the withdrawal', { withdrawDocument: true }, { withdraw_document: true }]
	])('sends %s with the fields of the API', (_, targets, expected) => {
		expect(buildDryRunPayload(createProfileRequest(targets), ID)).toEqual({
			id: ID,
			category: 'personality_rights',
			case_reference: 'CASE-8',
			dry_run: true,
			subject: { type: 'profile', username: 'ada' },
			targets: expected
		});
	});

	it('needs at least one target', () => {
		expect(hasProfileTargets(NO_PROFILE_TARGETS)).toBe(false);
		expect(hasProfileTargets({ ...NO_PROFILE_TARGETS, elements: 'all' })).toBe(true);
	});
});

describe('case references', () => {
	it.each(['CASE-7', 'a', '2026.12_1', 'x'.repeat(100)])('accepts %s', (value) => {
		expect(isCaseReference(value)).toBe(true);
	});

	it.each(['', 'two words', 'Fäll', 'a/b', 'a\n', 'x'.repeat(101)])('rejects %j', (value) => {
		expect(isCaseReference(value)).toBe(false);
	});
});
