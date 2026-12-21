// SPDX-License-Identifier: AGPL-3.0-only

import type { ReportStatus } from './types.ts';

export type ReportActionKind =
	| 'acknowledged'
	| 'assessment'
	| 'decided'
	| 'reporter_informed'
	| 'authors_informed'
	| 'assigned'
	| 'urgency_set'
	| 'note'
	| 'closed'
	| 'reopened';

type NoteRule = 'required' | 'optional';

export interface ReportActionDescriptor {
	kind: ReportActionKind;
	note: NoteRule;
	urgency: 'required' | 'optional' | null;
	decision: boolean;
	assignee: boolean;
	affected: boolean;
	confirm: boolean;
	recordsOnly: boolean;
	isAllowed: (status: ReportStatus, caseFileDeleted: boolean) => boolean;
}

const isOpen = (status: ReportStatus) => status !== 'closed';

export const REPORT_ACTIONS: readonly ReportActionDescriptor[] = [
	{
		kind: 'acknowledged',
		note: 'optional',
		urgency: null,
		decision: false,
		assignee: false,
		affected: false,
		confirm: false,
		recordsOnly: false,
		isAllowed: (status) => status === 'received'
	},
	{
		kind: 'assessment',
		note: 'optional',
		urgency: 'optional',
		decision: false,
		assignee: false,
		affected: true,
		confirm: false,
		recordsOnly: false,
		isAllowed: (status) => status === 'acknowledged' || status === 'in_review'
	},
	{
		kind: 'decided',
		note: 'optional',
		urgency: null,
		decision: true,
		assignee: false,
		affected: true,
		confirm: true,
		recordsOnly: false,
		isAllowed: (status) => status === 'in_review'
	},
	{
		kind: 'reporter_informed',
		note: 'optional',
		urgency: null,
		decision: false,
		assignee: false,
		affected: false,
		confirm: false,
		recordsOnly: true,
		isAllowed: (status) => status === 'decided'
	},
	{
		kind: 'authors_informed',
		note: 'optional',
		urgency: null,
		decision: false,
		assignee: false,
		affected: false,
		confirm: false,
		recordsOnly: true,
		isAllowed: (status) => status === 'decided'
	},
	{
		kind: 'closed',
		note: 'optional',
		urgency: null,
		decision: false,
		assignee: false,
		affected: false,
		confirm: true,
		recordsOnly: false,
		isAllowed: (status) => status === 'decided'
	},
	{
		kind: 'reopened',
		note: 'optional',
		urgency: null,
		decision: false,
		assignee: false,
		affected: false,
		confirm: true,
		recordsOnly: false,
		isAllowed: (status) => status === 'closed'
	},
	{
		kind: 'assigned',
		note: 'optional',
		urgency: null,
		decision: false,
		assignee: true,
		affected: false,
		confirm: false,
		recordsOnly: false,
		isAllowed: isOpen
	},
	{
		kind: 'urgency_set',
		note: 'optional',
		urgency: 'required',
		decision: false,
		assignee: false,
		affected: false,
		confirm: false,
		recordsOnly: false,
		isAllowed: isOpen
	},
	{
		kind: 'note',
		note: 'required',
		urgency: null,
		decision: false,
		assignee: false,
		affected: false,
		confirm: false,
		recordsOnly: false,
		isAllowed: (_status, caseFileDeleted) => !caseFileDeleted
	}
];

export function listAllowedActions(
	status: ReportStatus,
	caseFileDeleted: boolean
): readonly ReportActionDescriptor[] {
	return REPORT_ACTIONS.filter((action) => action.isAllowed(status, caseFileDeleted));
}
