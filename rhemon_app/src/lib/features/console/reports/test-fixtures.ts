// SPDX-License-Identifier: AGPL-3.0-only

export const ARTICLE_ID = '0198f2d0-0000-7000-8000-000000000010';

export function createCaseBody(overrides: Record<string, unknown> = {}): Record<string, unknown> {
	return {
		id: '0198f2d0-0000-7000-8000-000000000001',
		case_reference: '2026-000042',
		category: 'copyright',
		status: 'received',
		urgency: null,
		decision: null,
		affected: {},
		assigned_to: null,
		assigned_username: null,
		received_at: '2026-12-20T10:00:00Z',
		acknowledged_at: null,
		assessed_at: null,
		decided_at: null,
		closed_at: null,
		case_file_deleted_at: null,
		target: null,
		...overrides
	};
}

export function createEventBody(overrides: Record<string, unknown> = {}): Record<string, unknown> {
	return {
		id: '0198f2d0-0000-7000-8000-000000000002',
		kind: 'received',
		actor_id: null,
		actor_username: null,
		status_after: 'received',
		urgency: null,
		decision: null,
		assigned_to: null,
		has_note: false,
		note: null,
		created_at: '2026-12-20T10:00:00Z',
		...overrides
	};
}
