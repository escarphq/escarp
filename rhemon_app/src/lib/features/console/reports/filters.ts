// SPDX-License-Identifier: AGPL-3.0-only

import {
	REPORT_CATEGORIES,
	REPORT_STATUSES,
	REPORT_TARGET_TYPES,
	REPORT_URGENCIES,
	isOneOf,
	type ReportCategory,
	type ReportStatus,
	type ReportTargetType,
	type ReportUrgency
} from './types.ts';

export const ASSIGNED_TO_ME = 'me';
export const ASSIGNED_TO_NOBODY = 'none';
export const DEFAULT_PAGE_SIZE = 50;

const MAX_ASSIGNEE_LENGTH = 64;

export interface ReportFilters {
	status: ReportStatus | null;
	category: ReportCategory | null;
	urgency: ReportUrgency | null;
	assignedTo: string | null;
	targetType: ReportTargetType | null;
}

export const NO_FILTERS: ReportFilters = {
	status: null,
	category: null,
	urgency: null,
	assignedTo: null,
	targetType: null
};

function pick<Value extends string>(
	values: readonly Value[],
	candidate: string | null
): Value | null {
	return isOneOf(values, candidate) ? candidate : null;
}

function readAssignee(candidate: string | null): string | null {
	if (candidate === null || candidate.length === 0 || candidate.length > MAX_ASSIGNEE_LENGTH) {
		return null;
	}
	return /\s/.test(candidate) ? null : candidate;
}

export function readReportFilters(search: string, extended: boolean): ReportFilters {
	const parameters = new URLSearchParams(search);
	const status = pick(REPORT_STATUSES, parameters.get('status'));
	if (!extended) return { ...NO_FILTERS, status };
	return {
		status,
		category: pick(REPORT_CATEGORIES, parameters.get('category')),
		urgency: pick(REPORT_URGENCIES, parameters.get('urgency')),
		assignedTo: readAssignee(parameters.get('assigned_to')),
		targetType: pick(REPORT_TARGET_TYPES, parameters.get('target_type'))
	};
}

function writeFilters(parameters: URLSearchParams, filters: ReportFilters, extended: boolean) {
	if (filters.status) parameters.set('status', filters.status);
	if (!extended) return;
	if (filters.category) parameters.set('category', filters.category);
	if (filters.urgency) parameters.set('urgency', filters.urgency);
	if (filters.assignedTo) parameters.set('assigned_to', filters.assignedTo);
	if (filters.targetType) parameters.set('target_type', filters.targetType);
}

export function buildPageSearch(filters: ReportFilters, extended: boolean): string {
	const parameters = new URLSearchParams();
	writeFilters(parameters, filters, extended);
	return parameters.toString();
}

export function buildApiSearch(
	filters: ReportFilters,
	cursor: string | null,
	extended: boolean
): string {
	const parameters = new URLSearchParams();
	writeFilters(parameters, filters, extended);
	if (cursor !== null) parameters.set('cursor', cursor);
	parameters.set('limit', String(DEFAULT_PAGE_SIZE));
	return `?${parameters.toString()}`;
}

export function hasActiveFilters(filters: ReportFilters): boolean {
	return Object.values(filters).some((value) => value !== null);
}
