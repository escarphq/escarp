// SPDX-License-Identifier: AGPL-3.0-only

export const DIGEST = 'a'.repeat(64);
export const OTHER_DIGEST = 'b'.repeat(64);
export const HEAD_ID = '01a29000-0000-7000-8000-000000000003';
export const MIDDLE_ID = '01a29000-0000-7000-8000-000000000002';
export const FIRST_ID = '01a29000-0000-7000-8000-000000000001';

export function createRevisionPreview(id: string, overrides: Record<string, unknown> = {}) {
	return {
		id,
		created_at: '2026-12-01T10:00:00Z',
		treatment: null,
		has_summary: false,
		redacts_summary: false,
		elements: [],
		...overrides
	};
}

export function createArticleDryRun(overrides: Record<string, unknown> = {}) {
	return {
		dry_run_digest: DIGEST,
		revisions: [
			createRevisionPreview(FIRST_ID),
			createRevisionPreview(MIDDLE_ID),
			createRevisionPreview(HEAD_ID)
		],
		head_not_selected_but_holds_target: false,
		drafts: { drafts: 0, unparseable_drafts: 0 },
		media_ids: [],
		implied_sources: [],
		renamed_elements: [],
		open_copies: { articles: [], profiles: [] },
		same_slug_addresses: [],
		translations_to_review: [],
		...overrides
	};
}

export function createProfileDryRun(overrides: Record<string, unknown> = {}) {
	return {
		dry_run_digest: DIGEST,
		document: null,
		biography: false,
		display_name: false,
		withdraw_document: false,
		drafts: { drafts: 0, unparseable_drafts: 0 },
		media_ids: [],
		implied_sources: [],
		open_copies: { articles: [], profiles: [] },
		...overrides
	};
}

export function createArticleResult(id: string, overrides: Record<string, unknown> = {}) {
	return {
		id,
		affected: {
			redacted_revisions: 2,
			remapped_revisions: 1,
			drafts: 0,
			addresses: 0,
			address_change_reasons: 0
		},
		media_ids: [],
		removed_media_ids: [],
		register: 'written',
		open_copies: { articles: [], profiles: [] },
		...overrides
	};
}

export function createProfileResult(id: string, overrides: Record<string, unknown> = {}) {
	return {
		id,
		affected: {
			document_redacted: true,
			document_withdrawn: false,
			biography_reset: true,
			display_name_reset: false,
			drafts: 0
		},
		media_ids: [],
		register: 'pending',
		open_copies: { articles: [], profiles: [] },
		...overrides
	};
}

export function createCheckBody(overrides: Record<string, unknown> = {}): Record<string, unknown> {
	return {
		case_reference: 'CASE-7',
		article_hits: [],
		article_hits_truncated: false,
		profile_hits: [],
		renamed_hits: [],
		translations: [],
		left_in_place: [],
		register_entries: [],
		...overrides
	};
}
