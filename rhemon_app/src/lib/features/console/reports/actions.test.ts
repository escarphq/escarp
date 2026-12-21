// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { listAllowedActions, REPORT_ACTIONS } from './actions.ts';
import { REPORT_STATUSES, type ReportStatus } from './types.ts';

function kinds(status: ReportStatus, caseFileDeleted = false): string[] {
	return listAllowedActions(status, caseFileDeleted).map((action) => action.kind);
}

describe('listAllowedActions', () => {
	it.each([
		['received', ['acknowledged', 'assigned', 'urgency_set', 'note']],
		['acknowledged', ['assessment', 'assigned', 'urgency_set', 'note']],
		['in_review', ['assessment', 'decided', 'assigned', 'urgency_set', 'note']],
		[
			'decided',
			['reporter_informed', 'authors_informed', 'closed', 'assigned', 'urgency_set', 'note']
		],
		['closed', ['reopened', 'note']]
	] as const)('allows exactly these steps in %s', (status, expected) => {
		expect(kinds(status)).toEqual(expected);
	});

	it('never allows notes once the case file is deleted', () => {
		for (const status of REPORT_STATUSES) {
			expect(kinds(status, true)).not.toContain('note');
		}
		expect(kinds('closed', true)).toEqual(['reopened']);
	});

	it('moves along the main path only one step at a time', () => {
		const progression = ['acknowledged', 'assessment', 'decided', 'closed'];
		for (const status of REPORT_STATUSES) {
			const offered = kinds(status).filter((kind) => progression.includes(kind));
			expect(offered.length).toBeLessThanOrEqual(2);
		}
		expect(kinds('received')).not.toContain('decided');
		expect(kinds('in_review')).not.toContain('closed');
	});

	it('marks the steps that only record an informed party', () => {
		const recordsOnly = REPORT_ACTIONS.filter((action) => action.recordsOnly).map(
			(action) => action.kind
		);
		expect(recordsOnly).toEqual(['reporter_informed', 'authors_informed']);
	});

	it('asks for confirmation before steps that are hard to take back', () => {
		const confirmed = REPORT_ACTIONS.filter((action) => action.confirm).map(
			(action) => action.kind
		);
		expect(confirmed).toEqual(['decided', 'closed', 'reopened']);
	});
});
