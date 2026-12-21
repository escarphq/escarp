// SPDX-License-Identifier: AGPL-3.0-only

import { localizedDateTimeFormat } from '#lib/i18n/formatting.ts';

const revisionDateFormat = localizedDateTimeFormat({ dateStyle: 'long', timeZone: 'UTC' });
const revisionTimeFormat = localizedDateTimeFormat({
	hour: '2-digit',
	minute: '2-digit',
	hourCycle: 'h23',
	timeZone: 'UTC'
});

export function formatRevisionDate(timestamp: string): string {
	return revisionDateFormat().format(new Date(timestamp));
}

export function formatRevisionTimestamp(timestamp: string): string {
	const date = new Date(timestamp);
	return `${revisionDateFormat().format(date)}, ${revisionTimeFormat().format(date)} UTC`;
}

export function formatRevisionTime(timestamp: string): string {
	return revisionTimeFormat().format(new Date(timestamp));
}
