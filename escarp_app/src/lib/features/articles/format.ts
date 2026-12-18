// SPDX-License-Identifier: AGPL-3.0-only

const dateFormatter = new Intl.DateTimeFormat('en', { dateStyle: 'medium', timeZone: 'UTC' });
const revisionDateFormatter = new Intl.DateTimeFormat('en', {
	dateStyle: 'long',
	timeZone: 'UTC'
});
const revisionTimeFormatter = new Intl.DateTimeFormat('en', {
	hour: '2-digit',
	minute: '2-digit',
	hourCycle: 'h23',
	timeZone: 'UTC'
});

export function formatArticleDate(isoDate: string): string {
	return dateFormatter.format(new Date(isoDate));
}

export function formatRevisionDate(timestamp: string): string {
	return revisionDateFormatter.format(new Date(timestamp));
}

export function formatRevisionTimestamp(timestamp: string): string {
	const date = new Date(timestamp);
	return `${revisionDateFormatter.format(date)}, ${revisionTimeFormatter.format(date)} UTC`;
}
