// SPDX-License-Identifier: AGPL-3.0-only

import { localizedDateTimeFormat } from '#lib/i18n/formatting.ts';

const recordTimeFormat = localizedDateTimeFormat({
	dateStyle: 'medium',
	timeStyle: 'medium',
	timeZone: 'UTC'
});

export function formatRecordTime(timestamp: string): string {
	return `${recordTimeFormat().format(new Date(timestamp))} UTC`;
}
