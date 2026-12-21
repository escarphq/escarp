// SPDX-License-Identifier: AGPL-3.0-only

export const HEAD_REVISION_ID = '01a28e00-0000-7000-8000-000000000004';
export const EDIT_REVISION_ID = '01a28e00-0000-7000-8000-000000000003';
export const PARENT_REVISION_ID = '01a28e00-0000-7000-8000-000000000002';
export const ROOT_REVISION_ID = '01a28e00-0000-7000-8000-000000000001';

const SECTION = { node_id: 'geology', title: 'Geology' };

export function createRevisionBody(
	id: string,
	parentId: string | null,
	overrides: Record<string, unknown> = {}
) {
	return {
		id,
		parent_id: parentId,
		author: { id: '0198f2d0-0000-7000-8000-000000000030', username: 'editor' },
		summary: `Summary ${id.at(-1)}`,
		summary_redacted: false,
		created_at: `2026-12-0${id.at(-1)}T09:15:00Z`,
		restored_from: null,
		reverted_revision_id: null,
		licence: null,
		redacted_at: null,
		...overrides
	};
}

export function createChangeBody(overrides: Record<string, unknown> = {}) {
	return {
		id: 'node:text:content',
		target: 'node',
		target_id: 'text',
		node_type: 'text',
		aspect: 'content',
		action: 'changed',
		before: createTextFragment('Granite is soft.'),
		after: createTextFragment('Granite is hard.'),
		text: [
			{ operation: 'equal', kind: 'text', text: 'Granite is ' },
			{ operation: 'delete', kind: 'text', text: 'soft' },
			{ operation: 'insert', kind: 'text', text: 'hard' },
			{ operation: 'equal', kind: 'text', text: '.' }
		],
		section: SECTION,
		...overrides
	};
}

export function createTextFragment(text: string, marks?: unknown[]) {
	return {
		type: 'text',
		blocks: [{ id: 'block', type: 'paragraph', content: [{ type: 'text', text, marks }] }]
	};
}

export function createSourceChangeBody(overrides: Record<string, unknown> = {}) {
	return createChangeBody({
		id: 'source:atlas',
		target: 'source',
		target_id: 'atlas',
		node_type: null,
		aspect: 'source',
		action: 'added',
		before: null,
		after: { csl: { type: 'book', title: 'Rock atlas' } },
		text: null,
		section: null,
		...overrides
	});
}

export function createLayoutChangeBody(id = 'node:figure:presentation') {
	return createChangeBody({
		id,
		target_id: id,
		node_type: 'figure',
		aspect: 'presentation',
		before: { type: 'figure' },
		after: { type: 'figure' },
		text: null
	});
}

export function createComparisonBody(changes: unknown[], overrides: Record<string, unknown> = {}) {
	return {
		article: {
			id: '0198f2d0-0000-7000-8000-000000000010',
			language: 'en',
			slug: 'granite',
			title: 'Granite',
			title_redacted: false,
			text_kind: 'article'
		},
		from: createRevisionBody(PARENT_REVISION_ID, ROOT_REVISION_ID),
		to: createRevisionBody(EDIT_REVISION_ID, PARENT_REVISION_ID),
		changes,
		truncated: false,
		...overrides
	};
}
