// SPDX-License-Identifier: AGPL-3.0-only

const dateFormatter = new Intl.DateTimeFormat('en', { dateStyle: 'medium', timeZone: 'UTC' });

export function formatArticleDate(isoDate: string): string {
	return dateFormatter.format(new Date(isoDate));
}
