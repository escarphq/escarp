// SPDX-License-Identifier: AGPL-3.0-only

import type { DocumentNode } from '#lib/features/documents/types.ts';
import { hasOnlyFields } from './copyable-content.ts';

const SERIES_FIELDS: ReadonlySet<string> = new Set(['name', 'color', 'values']);
const CATEGORY_AXIS_FIELDS: ReadonlySet<string> = new Set(['title']);
const VALUE_AXIS_FIELDS: ReadonlySet<string> = new Set(['title', 'min', 'max']);

export function isCopyableChart({ series, xAxis, yAxis }: DocumentNode): boolean {
	return (
		(!Array.isArray(series) || series.every((entry) => hasOnlyFields(entry, SERIES_FIELDS))) &&
		(xAxis === undefined || hasOnlyFields(xAxis, CATEGORY_AXIS_FIELDS)) &&
		(yAxis === undefined || hasOnlyFields(yAxis, VALUE_AXIS_FIELDS))
	);
}
