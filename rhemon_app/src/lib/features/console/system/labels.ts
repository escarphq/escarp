// SPDX-License-Identifier: AGPL-3.0-only

import { localizedNumberFormat } from '#lib/i18n/formatting.ts';
import { m } from '#lib/paraglide/messages.js';
import type { SystemQueue } from './api.ts';

export type StateTone = 'good' | 'attention' | 'neutral';

interface StateLabel {
	label: () => string;
	tone: StateTone;
}

const SECONDS_PER_MINUTE = 60;
const SECONDS_PER_HOUR = 3600;
const SECONDS_PER_DAY = 86_400;

const STATE_LABELS: ReadonlyMap<string, StateLabel> = new Map([
	['ok', { label: m.console_system_state_ok, tone: 'good' }],
	['delayed', { label: m.console_system_state_delayed, tone: 'attention' }],
	['failing', { label: m.console_system_state_failing, tone: 'attention' }],
	['disabled', { label: m.console_system_state_disabled, tone: 'neutral' }],
	['unavailable', { label: m.console_system_state_unavailable, tone: 'attention' }],
	['mismatch', { label: m.console_system_state_mismatch, tone: 'attention' }],
	['outstanding', { label: m.console_system_state_outstanding, tone: 'attention' }]
]);

const UNKNOWN_STATE: StateLabel = { label: m.console_system_state_unknown, tone: 'neutral' };

const QUEUE_LABELS: Record<SystemQueue, () => string> = {
	email_verification: m.console_system_queue_email_verification,
	password_reset: m.console_system_queue_password_reset,
	media_processing: m.console_system_queue_media_processing,
	media_deletion: m.console_system_queue_media_deletion,
	search_indexing: m.console_system_queue_search_indexing,
	redaction_register: m.console_system_queue_redaction_register
};

export function describeSystemState(state: string): { label: string; tone: StateTone } {
	const known = STATE_LABELS.get(state) ?? UNKNOWN_STATE;
	return { label: known.label(), tone: known.tone };
}

export function describeQueue(queue: SystemQueue): string {
	return QUEUE_LABELS[queue]();
}

const durationFormats = {
	second: localizedNumberFormat({ style: 'unit', unit: 'second', unitDisplay: 'long' }),
	minute: localizedNumberFormat({ style: 'unit', unit: 'minute', unitDisplay: 'long' }),
	hour: localizedNumberFormat({ style: 'unit', unit: 'hour', unitDisplay: 'long' }),
	day: localizedNumberFormat({ style: 'unit', unit: 'day', unitDisplay: 'long' })
};

const countFormat = localizedNumberFormat();

export function formatDuration(seconds: number): string {
	if (seconds < SECONDS_PER_MINUTE) return durationFormats.second().format(seconds);
	if (seconds < SECONDS_PER_HOUR) {
		return durationFormats.minute().format(Math.floor(seconds / SECONDS_PER_MINUTE));
	}
	if (seconds < SECONDS_PER_DAY) {
		return durationFormats.hour().format(Math.floor(seconds / SECONDS_PER_HOUR));
	}
	return durationFormats.day().format(Math.floor(seconds / SECONDS_PER_DAY));
}

export function formatCount(count: number): string {
	return countFormat().format(count);
}
