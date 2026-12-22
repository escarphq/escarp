// SPDX-License-Identifier: AGPL-3.0-only

import type { RevisionInfo } from './api.ts';

const MONTH_LENGTH = 'yyyy-mm'.length;

export interface RevisionMonth {
	month: string;
	timestamp: string;
	revisions: RevisionInfo[];
}

export function groupRevisionsByMonth(revisions: readonly RevisionInfo[]): RevisionMonth[] {
	const months: RevisionMonth[] = [];
	for (const revision of revisions) {
		const month = new Date(revision.createdAt).toISOString().slice(0, MONTH_LENGTH);
		const last = months.at(-1);
		if (last?.month === month) last.revisions.push(revision);
		else months.push({ month, timestamp: revision.createdAt, revisions: [revision] });
	}
	return months;
}
