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

function createValues(overrides: Partial<ReportActionValues> = {}, extended = false) {
	const reportCase = readReportCase(createCaseBody({ affected: { articles: [ARTICLE_ID] } }));
	if (!reportCase) throw new Error('fixture');
	return { ...createActionValues(reportCase.affected, extended), ...overrides };
}

describe('buildActionRequest', () => {
	it('sends only the kind for an acknowledgement', () => {
		expect(buildActionRequest(describeAction('acknowledged'), createValues(), false)).toEqual({
			ok: true,
			request: { kind: 'acknowledged' }
		});
	});

	it('requires a note for a note', () => {
		const outcome = buildActionRequest(describeAction('note'), createValues({ note: '  ' }), false);
		expect(outcome).toEqual({ ok: false, problems: { note: 'note_missing' } });
	});

	it('trims and normalizes the note', () => {
		const outcome = buildActionRequest(
			describeAction('note'),
			createValues({ note: ' First\r\nSecond \n' }),
			false
		);
		expect(outcome).toEqual({ ok: true, request: { kind: 'note', note: 'First\nSecond' } });
	});

	it('limits the note', () => {
		const long = createValues({ note: 'x'.repeat(MAX_NOTE_CHARACTERS + 1) });
		expect(buildActionRequest(describeAction('note'), long, false)).toMatchObject({
			ok: false,
			problems: { note: 'note_too_long' }
		});
		const lines = createValues({ note: 'x\n'.repeat(101) });
		expect(buildActionRequest(describeAction('note'), lines, false)).toMatchObject({
			ok: false,
			problems: { note: 'note_too_many_lines' }
		});
	});

	it('requires an urgency, but not for an assessment', () => {
		expect(buildActionRequest(describeAction('urgency_set'), createValues(), false)).toEqual({
			ok: false,
			problems: { urgency: 'urgency_missing' }
		});
		expect(
			buildActionRequest(describeAction('urgency_set'), createValues({ urgency: 'urgent' }), false)
		).toEqual({ ok: true, request: { kind: 'urgency_set', urgency: 'urgent' } });
		const assessment = buildActionRequest(describeAction('assessment'), createValues(), false);
		expect(assessment).toMatchObject({ ok: true });
		expect(assessment.ok && assessment.request.urgency).toBeUndefined();
	});

	it('requires a known decision', () => {
		expect(buildActionRequest(describeAction('decided'), createValues(), false)).toMatchObject({
			ok: false,
			problems: { decision: 'decision_missing' }
		});
		expect(
			buildActionRequest(describeAction('decided'), createValues({ decision: 'banned' }), false)
		).toMatchObject({ ok: false });
	});

	it('requires a username without spaces for an assignment', () => {
		const assign = describeAction('assigned');
		expect(buildActionRequest(assign, createValues(), false)).toMatchObject({
			problems: { assignee: 'assignee_missing' }
		});
		expect(buildActionRequest(assign, createValues({ assignee: 'a b' }), false)).toMatchObject({
			problems: { assignee: 'assignee_invalid' }
		});
		expect(buildActionRequest(assign, createValues({ assignee: ' ada ' }), false)).toEqual({
			ok: true,
			request: { kind: 'assigned', assigned_to: 'ada' }
		});
	});

	it('sends the affected identifiers, which replace the previous set', () => {
		const values = createValues();
		values.affected.media = `${MEDIA_ID.toUpperCase()}, ${MEDIA_ID}\n`;
		const outcome = buildActionRequest(describeAction('assessment'), values, false);
		expect(outcome).toEqual({
			ok: true,
			request: {
				kind: 'assessment',
				affected: { articles: [ARTICLE_ID], revisions: [], media: [MEDIA_ID] }
			}
		});
	});

	it('does not send accounts or comments without the extended contract', () => {
		const outcome = buildActionRequest(
			describeAction('decided'),
			createValues({ decision: 'other' }),
			false
		);
		expect(outcome.ok && Object.keys(outcome.request.affected ?? {})).toEqual([
			'articles',
			'revisions',
			'media'
		]);
	});

	it('sends accounts and comments with the extended contract', () => {
		const values = createValues({ decision: 'other' }, true);
		const outcome = buildActionRequest(describeAction('decided'), values, true);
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
		expect(buildActionRequest(describeAction('assessment'), invalid, false)).toEqual({
			ok: false,
			problems: { affected: { kind: 'articles', problem: 'affected_invalid' } }
		});
		const many = createValues();
		many.affected.revisions = Array.from(
			{ length: MAX_AFFECTED_PER_KIND + 1 },
			(_, index) => `0198f2d0-0000-7000-8000-${String(index).padStart(12, '0')}`
		).join('\n');
		expect(buildActionRequest(describeAction('assessment'), many, false)).toEqual({
			ok: false,
			problems: { affected: { kind: 'revisions', problem: 'affected_too_many' } }
		});
	});

	it('ignores unused fields', () => {
		const values = createValues({ urgency: 'urgent', decision: 'other', assignee: 'ada' });
		expect(buildActionRequest(describeAction('closed'), values, false)).toEqual({
			ok: true,
			request: { kind: 'closed' }
		});
	});
});
