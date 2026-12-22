// SPDX-License-Identifier: AGPL-3.0-only

import { getApiJson, interpretResult, isRecord, type ApiOutcome } from '#lib/api/client.ts';
import { readTimestamp } from '#lib/api/timestamps.ts';
import { isOneOf } from '../reports/types.ts';
import { readOptionalCount } from '../values.ts';

export const SYSTEM_QUEUES = [
	'email_verification',
	'password_reset',
	'media_processing',
	'media_deletion',
	'search_indexing',
	'redaction_register'
] as const;

export type SystemQueue = (typeof SYSTEM_QUEUES)[number];

export interface QueueStatus {
	name: SystemQueue;
	pending: number | null;
	oldestAgeSeconds: number | null;
	state: string;
}

export interface SystemStatus {
	checkedAt: string;
	databaseState: string;
	search: { state: string; lagSeconds: number | null };
	registerState: string;
	queues: readonly QueueStatus[];
}

function readState(value: unknown): string | null {
	return isRecord(value) && typeof value.state === 'string' ? value.state : null;
}

function readQueue(value: unknown): QueueStatus | null | undefined {
	if (!isRecord(value) || typeof value.name !== 'string') return undefined;
	if (!isOneOf(SYSTEM_QUEUES, value.name)) return null;
	const pending = readOptionalCount(value.pending);
	const oldestAgeSeconds = readOptionalCount(value.oldest_age_seconds);
	if (typeof value.state !== 'string' || pending === undefined || oldestAgeSeconds === undefined) {
		return undefined;
	}
	return { name: value.name, pending, oldestAgeSeconds, state: value.state };
}

function readQueues(value: unknown): QueueStatus[] | null {
	if (!Array.isArray(value)) return null;
	const queues: QueueStatus[] = [];
	for (const entry of value) {
		const queue = readQueue(entry);
		if (queue === undefined) return null;
		if (queue !== null) queues.push(queue);
	}
	return queues;
}

export function readSystemStatus(body: unknown): SystemStatus | null {
	if (!isRecord(body)) return null;
	const checkedAt = readTimestamp(body.checked_at);
	const databaseState = readState(body.database);
	const searchState = readState(body.search);
	const lagSeconds = isRecord(body.search) ? readOptionalCount(body.search.lag_seconds) : undefined;
	const registerState = readState(body.register);
	const queues = readQueues(body.queues);
	if (checkedAt === null || databaseState === null || registerState === null) return null;
	if (searchState === null || lagSeconds === undefined || queues === null) return null;
	return {
		checkedAt,
		databaseState,
		search: { state: searchState, lagSeconds },
		registerState,
		queues
	};
}

export async function loadSystemStatus(): Promise<ApiOutcome<SystemStatus>> {
	return interpretResult(await getApiJson('/api/v1/instance/status'), readSystemStatus);
}
