// SPDX-License-Identifier: AGPL-3.0-only

import {
	getApiJson,
	interpretResult,
	isRecord,
	readAll,
	type ApiOutcome
} from '#lib/api/client.ts';
import { listApiFilters, type AuditFilter } from './filter.ts';

export interface AuditActor {
	id: string;
	username: string | null;
}

export interface AuditTarget {
	type: string;
	id: string;
	username: string | null;
}

export interface AuditEntry {
	id: string;
	occurredAt: string;
	action: string;
	actor: AuditActor | null;
	target: AuditTarget;
	details: Readonly<Record<string, unknown>>;
}

export interface AuditPage {
	entries: AuditEntry[];
	nextBefore: string | null;
}

const PAGE_SIZE = 50;

function readUsername(value: unknown): string | null {
	return typeof value === 'string' && value !== '' ? value : null;
}

function readActor(value: unknown): AuditActor | null | undefined {
	if (value === null) return null;
	if (!isRecord(value) || typeof value.id !== 'string') return undefined;
	return { id: value.id, username: readUsername(value.username) };
}

function readTarget(value: unknown): AuditTarget | null {
	if (!isRecord(value) || typeof value.id !== 'string' || typeof value.type !== 'string') {
		return null;
	}
	return { type: value.type, id: value.id, username: readUsername(value.username) };
}

function readAuditEntry(value: unknown): AuditEntry | null {
	if (!isRecord(value)) return null;
	const { id, occurred_at: occurredAt, action, details } = value;
	const actor = readActor(value.actor);
	const target = readTarget(value.target);
	if (typeof id !== 'string' || typeof occurredAt !== 'string' || typeof action !== 'string') {
		return null;
	}
	if (actor === undefined || target === null || !isRecord(details)) return null;
	return { id, occurredAt, action, actor, target, details };
}

export function readAuditPage(body: unknown): AuditPage | null {
	if (!isRecord(body)) return null;
	const entries = readAll(body.entries, readAuditEntry);
	const { next_before: nextBefore } = body;
	if (entries === null || (nextBefore !== null && typeof nextBefore !== 'string')) return null;
	return { entries, nextBefore };
}

export async function loadAuditPage(
	filter: AuditFilter,
	before: string | null
): Promise<ApiOutcome<AuditPage>> {
	const query = new URLSearchParams({ limit: String(PAGE_SIZE) });
	for (const [name, value] of listApiFilters(filter)) query.set(name, value);
	if (before !== null) query.set('before', before);
	return interpretResult(await getApiJson(`/api/v1/audit-log?${query.toString()}`), readAuditPage);
}
