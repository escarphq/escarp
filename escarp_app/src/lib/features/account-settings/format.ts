// SPDX-License-Identifier: AGPL-3.0-only

const dateFormatter = new Intl.DateTimeFormat('en', { dateStyle: 'long' });
const dateTimeFormatter = new Intl.DateTimeFormat('en', {
	dateStyle: 'medium',
	timeStyle: 'short'
});

export function formatDate(timestamp: string): string {
	return dateFormatter.format(new Date(timestamp));
}

export function formatDateTime(timestamp: string): string {
	return dateTimeFormatter.format(new Date(timestamp));
}
