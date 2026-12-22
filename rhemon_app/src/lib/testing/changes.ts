// SPDX-License-Identifier: AGPL-3.0-only

import type { Change, ChangeArticle } from '#lib/features/changes/api.ts';

export const CHANGE_ID = '01a28e00-0000-7000-8000-000000000001';
export const ARTICLE_ID = '01a28e00-0000-7000-8000-000000000002';
export const REVISION_ID = '01a28e00-0000-7000-8000-000000000003';
export const PARENT_ID = '01a28e00-0000-7000-8000-000000000004';
export const ACTOR_ID = '01a28e00-0000-7000-8000-000000000005';

export const ARTICLE_JSON = {
	id: ARTICLE_ID,
	language: 'en',
	slug: 'granite',
	title: 'Granite',
	title_redacted: false,
	text_kind: 'article'
};

export const REVISION_JSON = {
	id: REVISION_ID,
	parent_id: PARENT_ID,
	summary: 'Add the melting point',
	summary_redacted: false,
	redacted_at: null,
	restored_from_revision_id: null,
	reverted_revision_id: null,
	translation_source: null
};

export function createChangeJson(overrides: Record<string, unknown> = {}): Record<string, unknown> {
	return {
		id: CHANGE_ID,
		kind: 'edited',
		created_at: '2026-12-18T14:32:00Z',
		article: ARTICLE_JSON,
		actor: { id: ACTOR_ID, username: 'ada' },
		revision: REVISION_JSON,
		details: null,
		...overrides
	};
}

export function createChangeArticle(overrides: Partial<ChangeArticle> = {}): ChangeArticle {
	return {
		id: ARTICLE_ID,
		language: 'en',
		slug: 'granite',
		title: 'Granite',
		titleRedacted: false,
		...overrides
	};
}

export function createChange(overrides: Partial<Change> = {}): Change {
	return {
		id: CHANGE_ID,
		kind: 'edited',
		createdAt: '2026-12-18T14:32:00Z',
		article: createChangeArticle(),
		actor: { id: ACTOR_ID, username: 'ada', kind: 'user' },
		revision: {
			id: REVISION_ID,
			parentId: PARENT_ID,
			summary: 'Add the melting point',
			summaryRedacted: false,
			restoredFromRevisionId: null,
			revertedRevisionId: null,
			translationSource: null
		},
		details: null,
		...overrides
	};
}
