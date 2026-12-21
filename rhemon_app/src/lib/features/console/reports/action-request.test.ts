// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import {
	buildActionRequest,
	createActionValues,
	MAX_AFFECTED_PER_KIND,
	MAX_NOTE_CHARACTERS,
	type ReportActionValues
} from './action-request.ts';
import { REPORT_ACTIONS, type ReportActionKind } from './actions.ts';
import { readReportCase } from './read.ts';
import { ARTICLE_ID, createCaseBody } from './test-fixtures.ts';

const MEDIA_ID = '0198f2d0-0000-7000-8000-000000000020';

function describeAction(kind: ReportActionKind) {
	const action = REPORT_ACTIONS.find((candidate) => candidate.kind === kind);
	if (!action) throw new Error(kind);
	return action;
}

function createValues(overrides: Partial<ReportActionValues> = {}) {
	const reportCase = readReportCase(createCaseBody({ affected: { articles: [ARTICLE_ID] } }));
	if (!reportCase) throw new Error('fixture');
	return { ...createActionValues(reportCase.affected), ...overrides };
}

describe('buildActionRequest', () => {
	it('sends only the kind for an acknowledgement', () => {
		expect(buildActionRequest(describeAction('acknowledged'), createValues())).toEqual({
			ok: true,
			request: { kind: 'acknowledged' }
		});
	});

	it('requires a note for a note', () => {
		const outcome = buildActionRequest(describeAction('note'), createValues({ note: '  ' }));
		expect(outcome).toEqual({ ok: false, problems: { note: 'note_missing' } });
	});

	it('trims and normalizes the note', () => {
		const outcome = buildActionRequest(
			describeAction('note'),
			createValues({ note: ' First\r\nSecond \n' })
		);
		expect(outcome).toEqual({ ok: true, request: { kind: 'note', note: 'First\nSecond' } });
	});

	it('limits the note', () => {
		const long = createValues({ note: 'x'.repeat(MAX_NOTE_CHARACTERS + 1) });
		expect(buildActionRequest(describeAction('note'), long)).toMatchObject({
			ok: false,
			problems: { note: 'note_too_long' }
		});
		const lines = createValues({ note: 'x\n'.repeat(101) });
		expect(buildActionRequest(describeAction('note'), lines)).toMatchObject({
			ok: false,
			problems: { note: 'note_too_many_lines' }
		});
	});

	it('requires an urgency, but not for an assessment', () => {
		expect(buildActionRequest(describeAction('urgency_set'), createValues())).toEqual({
			ok: false,
			problems: { urgency: 'urgency_missing' }
		});
		expect(
			buildActionRequest(describeAction('urgency_set'), createValues({ urgency: 'urgent' }))
		).toEqual({ ok: true, request: { kind: 'urgency_set', urgency: 'urgent' } });
		const assessment = buildActionRequest(describeAction('assessment'), createValues());
		expect(assessment).toMatchObject({ ok: true });
		expect(assessment.ok && assessment.request.urgency).toBeUndefined();
	});

	it('requires a known decision', () => {
		expect(buildActionRequest(describeAction('decided'), createValues())).toMatchObject({
			ok: false,
			problems: { decision: 'decision_missing' }
		});
		expect(
			buildActionRequest(describeAction('decided'), createValues({ decision: 'banned' }))
		).toMatchObject({ ok: false });
	});

	it('requires a username without spaces for an assignment', () => {
		const assign = describeAction('assigned');
		expect(buildActionRequest(assign, createValues())).toMatchObject({
			problems: { assignee: 'assignee_missing' }
		});
		expect(buildActionRequest(assign, createValues({ assignee: 'a b' }))).toMatchObject({
			problems: { assignee: 'assignee_invalid' }
		});
		expect(buildActionRequest(assign, createValues({ assignee: ' ada ' }))).toEqual({
			ok: true,
			request: { kind: 'assigned', assigned_to: 'ada' }
		});
	});

	it('sends the affected identifiers, which replace the previous set', () => {
		const values = createValues();
		values.affected.media = `${MEDIA_ID.toUpperCase()}, ${MEDIA_ID}\n`;
		const outcome = buildActionRequest(describeAction('assessment'), values);
		expect(outcome).toEqual({
			ok: true,
			request: {
				kind: 'assessment',
				affected: {
					articles: [ARTICLE_ID],
					revisions: [],
					media: [MEDIA_ID],
					accounts: [],
					comments: []
				}
			}
		});
	});

	it('sends every kind of affected identifiers', () => {
		const values = createValues({ decision: 'other' });
		const outcome = buildActionRequest(describeAction('decided'), values);
		expect(outcome.ok && Object.keys(outcome.request.affected ?? {})).toEqual([
			'articles',
			'revisions',
			'media',
			'accounts',
			'comments'
		]);
	});

	it('rejects identifiers that are not UUIDs and too long lists', () => {
		const invalid = createValues();
		invalid.affected.articles = 'not-an-id';
		expect(buildActionRequest(describeAction('assessment'), invalid)).toEqual({
			ok: false,
			problems: { affected: { kind: 'articles', problem: 'affected_invalid' } }
		});
		const many = createValues();
		many.affected.revisions = Array.from(
			{ length: MAX_AFFECTED_PER_KIND + 1 },
			(_, index) => `0198f2d0-0000-7000-8000-${String(index).padStart(12, '0')}`
		).join('\n');
		expect(buildActionRequest(describeAction('assessment'), many)).toEqual({
			ok: false,
			problems: { affected: { kind: 'revisions', problem: 'affected_too_many' } }
		});
	});

	it('ignores unused fields', () => {
		const values = createValues({ urgency: 'urgent', decision: 'other', assignee: 'ada' });
		expect(buildActionRequest(describeAction('closed'), values)).toEqual({
			ok: true,
			request: { kind: 'closed' }
		});
	});
});
