// SPDX-License-Identifier: AGPL-3.0-only

import { localizedDateTimeFormat } from '#lib/i18n/formatting.ts';

const dateFormat = localizedDateTimeFormat({ dateStyle: 'long' });
const dateTimeFormat = localizedDateTimeFormat({ dateStyle: 'medium', timeStyle: 'short' });

export function formatDate(timestamp: string): string {
	return dateFormat().format(new Date(timestamp));
}

export function formatDateTime(timestamp: string): string {
	return dateTimeFormat().format(new Date(timestamp));
}
