// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import {
	readCreatedEvent,
	readReportCase,
	readReportCaseDetail,
	readReportCaseEvent,
	readReportCasePage
} from './read.ts';
import { ARTICLE_ID, createCaseBody, createEventBody } from './test-fixtures.ts';

describe('readReportCase', () => {
	it('reads a new case with empty affected lists', () => {
		expect(readReportCase(createCaseBody())).toMatchObject({
			reference: '2026-000042',
			category: 'copyright',
			status: 'received',
			urgency: null,
			assignedUsername: null,
			target: null,
			affected: { articles: [], revisions: [], media: [], accounts: [], comments: [] }
		});
	});

	it('reads every optional value of a decided case', () => {
		const reportCase = readReportCase(
			createCaseBody({
				status: 'decided',
				urgency: 'urgent',
				decision: 'media_removed',
				assigned_to: ARTICLE_ID,
				assigned_username: 'ada',
				affected: { articles: [ARTICLE_ID], media: [], accounts: [ARTICLE_ID] },
				decided_at: '2026-12-21T09:00:00Z'
			})
		);
		expect(reportCase).toMatchObject({
			status: 'decided',
			urgency: 'urgent',
			decision: 'media_removed',
			assignedUsername: 'ada',
			decidedAt: '2026-12-21T09:00:00Z'
		});
		expect(reportCase?.affected.articles).toEqual([ARTICLE_ID]);
		expect(reportCase?.affected.accounts).toEqual([ARTICLE_ID]);
	});

	it('reads the optional target tolerantly', () => {
		expect(
			readReportCase(createCaseBody({ target: { type: 'article', id: ARTICLE_ID } }))?.target
		).toEqual({ type: 'article', id: ARTICLE_ID });
		expect(
			readReportCase(createCaseBody({ target: { type: 'future', id: ARTICLE_ID } }))?.target
		).toEqual({ type: 'future', id: ARTICLE_ID });
		expect(readReportCase(createCaseBody({ target: 'article' }))?.target).toBeNull();
		expect(readReportCase(createCaseBody({ target: null }))?.target).toBeNull();
	});

	it.each([
		['status', 'archived'],
		['category', 'spam'],
		['urgency', 'high'],
		['decision', 'banned'],
		['received_at', 1],
		['case_reference', null]
	])('rejects an invalid %s', (field, value) => {
		expect(readReportCase(createCaseBody({ [field]: value }))).toBeNull();
	});

	it('ignores malformed affected lists instead of failing', () => {
		expect(
			readReportCase(createCaseBody({ affected: { articles: [1, ARTICLE_ID], media: 'x' } }))
				?.affected
		).toMatchObject({ articles: [ARTICLE_ID], media: [] });
	});

	it.each([null, 'case', []])('rejects %j', (value) => {
		expect(readReportCase(value)).toBeNull();
	});
});

describe('readReportCaseEvent', () => {
	it('reads an event with a note', () => {
		expect(
			readReportCaseEvent(
				createEventBody({
					kind: 'note',
					actor_username: 'ada',
					has_note: true,
					note: 'Checked the source.'
				})
			)
		).toMatchObject({
			kind: 'note',
			actorUsername: 'ada',
			hasNote: true,
			note: 'Checked the source.'
		});
	});

	it('keeps unknown event kinds', () => {
		expect(readReportCaseEvent(createEventBody({ kind: 'escalated' }))?.kind).toBe('escalated');
	});

	it('rejects an event without a known status', () => {
		expect(readReportCaseEvent(createEventBody({ status_after: 'gone' }))).toBeNull();
	});
});

describe('readReportCasePage', () => {
	it('reads cases and the cursor', () => {
		const page = readReportCasePage({ cases: [createCaseBody()], next_cursor: ARTICLE_ID });
		expect(page?.cases).toHaveLength(1);
		expect(page?.nextCursor).toBe(ARTICLE_ID);
	});

	it('reads the last page', () => {
		expect(readReportCasePage({ cases: [], next_cursor: null })).toEqual({
			cases: [],
			nextCursor: null
		});
	});

	it('rejects a page with one invalid case', () => {
		expect(
			readReportCasePage({
				cases: [createCaseBody(), createCaseBody({ status: 'x' })],
				next_cursor: null
			})
		).toBeNull();
	});

	it('rejects a missing cursor field', () => {
		expect(readReportCasePage({ cases: [] })).toEqual({ cases: [], nextCursor: null });
		expect(readReportCasePage({ cases: [], next_cursor: 4 })).toBeNull();
	});
});

describe('readReportCaseDetail', () => {
	it('reads the case file and the events', () => {
		const detail = readReportCaseDetail({
			case: createCaseBody(),
			case_file: {
				target_url: 'https://rhemon.example/articles/topic',
				description: 'Copied text',
				contact_email: 'reporter@example.org'
			},
			events: [createEventBody()]
		});
		expect(detail?.caseFile).toEqual({
			targetUrl: 'https://rhemon.example/articles/topic',
			description: 'Copied text',
			contactEmail: 'reporter@example.org'
		});
		expect(detail?.events).toHaveLength(1);
	});

	it('reads a deleted case file as null', () => {
		expect(
			readReportCaseDetail({ case: createCaseBody(), case_file: null, events: [] })?.caseFile
		).toBeNull();
	});

	it('rejects a malformed case file', () => {
		expect(
			readReportCaseDetail({ case: createCaseBody(), case_file: { target_url: 'x' }, events: [] })
		).toBeNull();
	});
});

describe('readCreatedEvent', () => {
	it('reads the case and the event', () => {
		expect(readCreatedEvent({ case: createCaseBody(), event: createEventBody() })).not.toBeNull();
		expect(readCreatedEvent({ case: createCaseBody() })).toBeNull();
	});
});
