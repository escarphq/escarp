// SPDX-License-Identifier: AGPL-3.0-only

export type NumberFormatter = (value: number) => string;

const MAX_FRACTION_DIGITS = 20;
const SMALLEST_PLAIN_NUMBER = 1e-6;
const COMPACT_THRESHOLD = 1_000_000;
const COMPACT_FRACTION_DIGITS = 2;
const NO_BREAK_SPACE = '\u00a0';

export function createNumberFormatter(locale: string): NumberFormatter {
	const plain = new Intl.NumberFormat(locale, { maximumFractionDigits: MAX_FRACTION_DIGITS });
	const scientific = new Intl.NumberFormat(locale, {
		notation: 'scientific',
		maximumFractionDigits: MAX_FRACTION_DIGITS
	});
	return (value) =>
		value !== 0 && Math.abs(value) < SMALLEST_PLAIN_NUMBER
			? scientific.format(value)
			: plain.format(value);
}

export function createTickFormatter(ticks: readonly number[], locale: string): NumberFormatter {
	const plain = createNumberFormatter(locale);
	if (!ticks.some((tick) => Math.abs(tick) >= COMPACT_THRESHOLD)) return plain;
	const compact = new Intl.NumberFormat(locale, {
		notation: 'compact',
		maximumFractionDigits: COMPACT_FRACTION_DIGITS
	});
	const labels = new Set(ticks.map((tick) => compact.format(tick)));
	return labels.size === ticks.length ? (value) => compact.format(value) : plain;
}

export function createShareFormatter(locale: string): NumberFormatter {
	const format = new Intl.NumberFormat(locale, { style: 'percent', maximumFractionDigits: 1 });
	return (share) => format.format(share);
}

export function appendUnit(text: string, unit: string): string {
	return unit === '' ? text : `${text}${NO_BREAK_SPACE}${unit}`;
}
