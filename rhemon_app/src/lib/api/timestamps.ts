// SPDX-License-Identifier: AGPL-3.0-only

export function readTimestamp(value: unknown): string | null {
	return typeof value === 'string' && !Number.isNaN(Date.parse(value)) ? value : null;
}

export function readOptionalTimestamp(value: unknown): string | null | undefined {
	return value === null ? null : (readTimestamp(value) ?? undefined);
}
