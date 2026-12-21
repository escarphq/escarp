// SPDX-License-Identifier: AGPL-3.0-only

export const PRESET_DAYS = { days_1: 1, days_3: 3, days_7: 7, days_30: 30, days_90: 90 } as const;

export type PresetDuration = keyof typeof PRESET_DAYS;
export type Duration = PresetDuration | 'exact' | 'unlimited';

export interface EndChoice {
	duration: Duration;
	exactEnd: string;
}

export type ResolvedEnd =
	{ ok: true; expiresAt: string | null } | { ok: false; problem: 'missing' | 'past' };

export const PRESETS = Object.keys(PRESET_DAYS) as PresetDuration[];
export const DEFAULT_DURATION: Duration = 'days_7';

const DATE_TIME_INPUT_LENGTH = 'YYYY-MM-DDTHH:mm'.length;
const MILLISECONDS_PER_MINUTE = 60_000;

export function isPreset(duration: Duration): duration is PresetDuration {
	return Object.hasOwn(PRESET_DAYS, duration);
}

export function resolveEnd({ duration, exactEnd }: EndChoice, now: Date): ResolvedEnd {
	if (duration === 'unlimited') return { ok: true, expiresAt: null };
	if (isPreset(duration)) {
		const end = new Date(now);
		end.setDate(end.getDate() + PRESET_DAYS[duration]);
		return { ok: true, expiresAt: end.toISOString() };
	}
	const end = new Date(exactEnd);
	if (Number.isNaN(end.getTime())) return { ok: false, problem: 'missing' };
	if (end <= now) return { ok: false, problem: 'past' };
	return { ok: true, expiresAt: end.toISOString() };
}

export function toDateTimeInput(moment: Date): string {
	const localTime = moment.getTime() - moment.getTimezoneOffset() * MILLISECONDS_PER_MINUTE;
	return new Date(localTime).toISOString().slice(0, DATE_TIME_INPUT_LENGTH);
}

export function isPast(timestamp: string | null, now: Date): boolean {
	return timestamp !== null && new Date(timestamp) <= now;
}
