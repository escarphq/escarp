// SPDX-License-Identifier: AGPL-3.0-only

import type { ReportActionDescriptor } from './actions.ts';
import type { ReportEventRequest } from './api.ts';
import {
	BASE_AFFECTED_KINDS,
	EXTENDED_AFFECTED_KINDS,
	REPORT_DECISIONS,
	REPORT_URGENCIES,
	isOneOf,
	type AffectedKind,
	type ReportAffected
} from './types.ts';

export const MAX_NOTE_CHARACTERS = 5000;
export const MAX_NOTE_LINES = 100;
export const MAX_AFFECTED_PER_KIND = 100;
export const MAX_ASSIGNEE_CHARACTERS = 64;

const IDENTIFIER_PATTERN = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
const IDENTIFIER_SEPARATOR = /[\s,;]+/;

export interface ReportActionValues {
	note: string;
	urgency: string;
	decision: string;
	assignee: string;
	affected: Record<AffectedKind, string>;
}

export type ReportActionProblem =
	| 'note_missing'
	| 'note_too_long'
	| 'note_too_many_lines'
	| 'urgency_missing'
	| 'decision_missing'
	| 'assignee_missing'
	| 'assignee_invalid'
	| 'affected_invalid'
	| 'affected_too_many';

export interface ReportActionProblems {
	note?: ReportActionProblem;
	urgency?: ReportActionProblem;
	decision?: ReportActionProblem;
	assignee?: ReportActionProblem;
	affected?: { kind: AffectedKind; problem: ReportActionProblem };
}

export type ReportActionOutcome =
	{ ok: true; request: ReportEventRequest } | { ok: false; problems: ReportActionProblems };

export function listAffectedKinds(extended: boolean): readonly AffectedKind[] {
	return extended ? [...BASE_AFFECTED_KINDS, ...EXTENDED_AFFECTED_KINDS] : BASE_AFFECTED_KINDS;
}

export function formatAffected(
	affected: ReportAffected,
	extended: boolean
): Record<AffectedKind, string> {
	const values = {} as Record<AffectedKind, string>;
	for (const kind of [...BASE_AFFECTED_KINDS, ...EXTENDED_AFFECTED_KINDS]) {
		values[kind] =
			extended || BASE_AFFECTED_KINDS.some((base) => base === kind)
				? affected[kind].join('\n')
				: '';
	}
	return values;
}

export function createActionValues(
	affected: ReportAffected,
	extended: boolean
): ReportActionValues {
	return {
		note: '',
		urgency: '',
		decision: '',
		assignee: '',
		affected: formatAffected(affected, extended)
	};
}

function parseIdentifiers(text: string): string[] {
	const identifiers = text
		.split(IDENTIFIER_SEPARATOR)
		.filter((entry) => entry.length > 0)
		.map((entry) => entry.toLowerCase());
	return [...new Set(identifiers)];
}

function checkNote(note: string, required: boolean): ReportActionProblem | undefined {
	if (note.length === 0) return required ? 'note_missing' : undefined;
	if (note.length > MAX_NOTE_CHARACTERS) return 'note_too_long';
	if (note.split('\n').length > MAX_NOTE_LINES) return 'note_too_many_lines';
	return undefined;
}

function checkAffected(
	values: ReportActionValues,
	extended: boolean
): { kind: AffectedKind; problem: ReportActionProblem } | undefined {
	for (const kind of listAffectedKinds(extended)) {
		const identifiers = parseIdentifiers(values.affected[kind]);
		if (identifiers.length > MAX_AFFECTED_PER_KIND) return { kind, problem: 'affected_too_many' };
		if (!identifiers.every((identifier) => IDENTIFIER_PATTERN.test(identifier))) {
			return { kind, problem: 'affected_invalid' };
		}
	}
	return undefined;
}

export function buildActionRequest(
	action: ReportActionDescriptor,
	values: ReportActionValues,
	extended: boolean
): ReportActionOutcome {
	const note = values.note.replace(/\r\n/g, '\n').trim();
	const assignee = values.assignee.trim();
	const problems: ReportActionProblems = {};

	const noteProblem = checkNote(note, action.note === 'required');
	if (noteProblem) problems.note = noteProblem;
	if (action.urgency === 'required' && !isOneOf(REPORT_URGENCIES, values.urgency)) {
		problems.urgency = 'urgency_missing';
	}
	if (action.decision && !isOneOf(REPORT_DECISIONS, values.decision)) {
		problems.decision = 'decision_missing';
	}
	if (action.assignee) {
		if (assignee.length === 0) problems.assignee = 'assignee_missing';
		else if (assignee.length > MAX_ASSIGNEE_CHARACTERS || /\s/.test(assignee)) {
			problems.assignee = 'assignee_invalid';
		}
	}
	if (action.affected) {
		const affectedProblem = checkAffected(values, extended);
		if (affectedProblem) problems.affected = affectedProblem;
	}
	if (Object.keys(problems).length > 0) return { ok: false, problems };

	const request: ReportEventRequest = { kind: action.kind };
	if (note.length > 0) request.note = note;
	if (action.urgency && isOneOf(REPORT_URGENCIES, values.urgency)) request.urgency = values.urgency;
	if (action.decision && isOneOf(REPORT_DECISIONS, values.decision)) {
		request.decision = values.decision;
	}
	if (action.assignee) request.assigned_to = assignee;
	if (action.affected) {
		request.affected = Object.fromEntries(
			listAffectedKinds(extended).map((kind) => [kind, parseIdentifiers(values.affected[kind])])
		);
	}
	return { ok: true, request };
}
