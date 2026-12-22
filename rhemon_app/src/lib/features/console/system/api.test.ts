// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { readSystemStatus } from './api.ts';
import { describeSystemState, formatDuration } from './labels.ts';

const status = {
	checked_at: '2026-12-22T10:00:00Z',
	database: { state: 'ok' },
	search: { state: 'delayed', lag_seconds: 900 },
	register: { state: 'ok' },
	queues: [
		{ name: 'email_verification', pending: null, oldest_age_seconds: null, state: 'ok' },
		{ name: 'media_processing', pending: 3, oldest_age_seconds: 42, state: 'ok' },
		{ name: 'future_queue', pending: 'many', state: 'ok' }
	]
};

describe('readSystemStatus', () => {
	it('reads the status and ignores unknown queues', () => {
		expect(readSystemStatus(status)).toEqual({
			checkedAt: '2026-12-22T10:00:00Z',
			databaseState: 'ok',
			search: { state: 'delayed', lagSeconds: 900 },
			registerState: 'ok',
			queues: [
				{ name: 'email_verification', pending: null, oldestAgeSeconds: null, state: 'ok' },
				{ name: 'media_processing', pending: 3, oldestAgeSeconds: 42, state: 'ok' }
			]
		});
	});

	it('keeps unknown states and rejects broken known queues', () => {
		const changed = readSystemStatus({ ...status, register: { state: 'rebuilding' } });
		expect(changed?.registerState).toBe('rebuilding');
		expect(
			readSystemStatus({
				...status,
				queues: [{ name: 'media_deletion', pending: -1, oldest_age_seconds: null, state: 'ok' }]
			})
		).toBeNull();
		expect(readSystemStatus({ ...status, search: { state: 'ok' } })).toBeNull();
	});
});

describe('the status labels', () => {
	it('shows unknown states neutrally', () => {
		expect(describeSystemState('failing')).toEqual({ label: 'Failing', tone: 'attention' });
		expect(describeSystemState('rebuilding')).toEqual({ label: 'Unknown state', tone: 'neutral' });
	});

	it('formats durations in the largest whole unit', () => {
		expect(formatDuration(42)).toBe('42 seconds');
		expect(formatDuration(900)).toBe('15 minutes');
		expect(formatDuration(7200)).toBe('2 hours');
		expect(formatDuration(172_800)).toBe('2 days');
	});
});
