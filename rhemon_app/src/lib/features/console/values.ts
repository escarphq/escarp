// SPDX-License-Identifier: AGPL-3.0-only

export function readCount(value: unknown): number | null {
	return typeof value === 'number' && Number.isInteger(value) && value >= 0 ? value : null;
}

export function readOptionalCount(value: unknown): number | null | undefined {
	return value === null ? null : (readCount(value) ?? undefined);
}
