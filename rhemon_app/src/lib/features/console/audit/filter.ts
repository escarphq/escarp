// SPDX-License-Identifier: AGPL-3.0-only

import type { AuditEntry } from './api.ts';

export interface AuditFilter {
	action: string;
	actor: string;
	targetType: string;
	from: string;
	until: string;
}

export const EMPTY_AUDIT_FILTER: AuditFilter = {
	action: '',
	actor: '',
	targetType: '',
	from: '',
	until: ''
};

const DAY_PATTERN = /^\d{4}-\d{2}-\d{2}$/;
const DAY_START = 'T00:00:00Z';
const DAY_MS = 24 * 60 * 60 * 1000;
const DOMAIN_WILDCARD = '.*';

function readDay(value: string | null): string {
	const day = value?.trim() ?? '';
	if (!DAY_PATTERN.test(day)) return '';
	const date = new Date(`${day}${DAY_START}`);
	return !Number.isNaN(date.getTime()) && date.toISOString().startsWith(day) ? day : '';
}

function normalizeActor(value: string): string {
	return value.trim().replace(/^@/, '').toLowerCase();
}

export function readAuditFilter(parameters: URLSearchParams): AuditFilter {
	return {
		action: parameters.get('action')?.trim() ?? '',
		actor: normalizeActor(parameters.get('actor') ?? ''),
		targetType: parameters.get('target_type')?.trim() ?? '',
		from: readDay(parameters.get('from')),
		until: readDay(parameters.get('until'))
	};
}

export function normalizeAuditFilter(filter: AuditFilter): AuditFilter {
	return {
		action: filter.action.trim(),
		actor: normalizeActor(filter.actor),
		targetType: filter.targetType.trim(),
		from: readDay(filter.from),
		until: readDay(filter.until)
	};
}

export function hasAuditFilter(filter: AuditFilter): boolean {
	return Object.values(filter).some((value) => value !== '');
}

export function isPeriodReversed({ from, until }: AuditFilter): boolean {
	return from !== '' && until !== '' && from > until;
}

function startNextDay(day: string): string {
	const nextDay = new Date(Date.parse(`${day}${DAY_START}`) + DAY_MS);
	return `${nextDay.toISOString().slice(0, day.length)}${DAY_START}`;
}

function listSetFilters(filter: AuditFilter, from: string, until: string): [string, string][] {
	const filters: [string, string][] = [
		['action', filter.action],
		['actor', filter.actor],
		['target_type', filter.targetType],
		['from', from],
		['until', until]
	];
	return filters.filter(([, value]) => value !== '');
}

export function listApiFilters(filter: AuditFilter): [string, string][] {
	return listSetFilters(
		filter,
		filter.from && `${filter.from}${DAY_START}`,
		filter.until && startNextDay(filter.until)
	);
}

export function createAuditQuery(filter: AuditFilter, before: string | null): string {
	const query = new URLSearchParams(listSetFilters(filter, filter.from, filter.until));
	if (before !== null) query.set('before', before);
	return query.toString();
}

function matchesAction(action: string, wanted: string): boolean {
	if (wanted === '') return true;
	return wanted.endsWith(DOMAIN_WILDCARD)
		? action.startsWith(wanted.slice(0, -1))
		: action === wanted;
}

function matchesActor(actor: AuditEntry['actor'], wanted: string): boolean {
	if (wanted === '') return true;
	return actor?.username?.toLowerCase() === wanted || actor?.id.toLowerCase() === wanted;
}

export function matchesAuditFilter(entry: AuditEntry, filter: AuditFilter): boolean {
	const time = Date.parse(entry.occurredAt);
	return (
		matchesAction(entry.action, filter.action) &&
		matchesActor(entry.actor, filter.actor) &&
		(filter.targetType === '' || entry.target.type === filter.targetType) &&
		(filter.from === '' || time >= Date.parse(`${filter.from}${DAY_START}`)) &&
		(filter.until === '' || time < Date.parse(startNextDay(filter.until)))
	);
}
