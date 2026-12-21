// SPDX-License-Identifier: AGPL-3.0-only

import { holdsPreservedEntries } from './unknown-content.ts';

export interface FactRow {
	id: string;
	label: unknown;
	value: unknown;
	removable: boolean;
}

export function listFactRows(entries: unknown): FactRow[] {
	if (!Array.isArray(entries)) return [];
	return entries.flatMap((entry: unknown) => {
		if (typeof entry !== 'object' || entry === null) return [];
		const { id, label, value } = entry as Record<string, unknown>;
		if (typeof id !== 'string') return [];
		return [{ id, label, value, removable: !holdsPreservedEntries([entry]) }];
	});
}
