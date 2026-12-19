// SPDX-License-Identifier: AGPL-3.0-only

const COLOR_PATTERN = /^#(?:[0-9a-f]{6}|[0-9a-f]{8})$/i;

export function resolveColor(color: unknown): string | undefined {
	return typeof color === 'string' && COLOR_PATTERN.test(color) ? color : undefined;
}
