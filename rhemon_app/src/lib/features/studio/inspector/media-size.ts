// SPDX-License-Identifier: AGPL-3.0-only

const MAX_RATIO_TERM = 32;
const RATIO_PRECISION = 2;

function greatestCommonDivisor(a: number, b: number): number {
	return b === 0 ? a : greatestCommonDivisor(b, a % b);
}

export function formatAspectRatio(width: number, height: number): string | undefined {
	if (!Number.isInteger(width) || !Number.isInteger(height) || width <= 0 || height <= 0) {
		return undefined;
	}
	const divisor = greatestCommonDivisor(width, height);
	const across = width / divisor;
	const down = height / divisor;
	if (across <= MAX_RATIO_TERM && down <= MAX_RATIO_TERM) return `${across}:${down}`;
	return `${(width / height).toFixed(RATIO_PRECISION)}:1`;
}
