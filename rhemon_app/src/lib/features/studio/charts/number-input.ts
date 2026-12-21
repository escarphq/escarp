// SPDX-License-Identifier: AGPL-3.0-only

import { isChartValue, type ChartValue } from '#lib/features/documents/charts.ts';

export type DecimalSeparator = '.' | ',';

export type ParsedNumber = { kind: 'value'; value: ChartValue } | { kind: 'invalid' };

const MISSING_MARKERS: ReadonlySet<string> = new Set([
	'',
	'-',
	'–',
	'—',
	'.',
	'..',
	'…',
	'n/a',
	'#n/a',
	'na',
	'k. a.',
	'k.a.'
]);

const DIGIT_SPACES = /(?<=\d)[\s'’](?=\d{3}(?!\d))/gu;
const MINUS_SIGNS = /^[−–—]/u;
const AFFIXES = /^\p{Sc}\s*|\s*[%‰\p{Sc}]$/gu;
const NUMBER = /^[+-]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?$/iu;
const GROUPED_BY_POINT = /^[+-]?\d{1,3}(?:\.\d{3})+(?:,\d*)?$/u;
const GROUPED_BY_COMMA = /^[+-]?\d{1,3}(?:,\d{2,3})*,\d{3}(?:\.\d*)?$/u;
const SINGLE_GROUP = /^[+-]?[1-9]\d{0,2}[.,]\d{3}$/u;

function normalize(text: string): string {
	return text
		.trim()
		.replace(AFFIXES, '')
		.replace(MINUS_SIGNS, '-')
		.replace(DIGIT_SPACES, '')
		.trim();
}

export function getDecimalSeparator(locale: string): DecimalSeparator {
	const parts = new Intl.NumberFormat(locale).formatToParts(0.5);
	return parts.find(({ type }) => type === 'decimal')?.value === ',' ? ',' : '.';
}

export function findDecimalSeparator(text: string): DecimalSeparator | undefined {
	const number = normalize(text);
	if (SINGLE_GROUP.test(number)) return undefined;
	const points = number.split('.').length - 1;
	const commas = number.split(',').length - 1;
	if (points === 0 && commas === 0) return undefined;
	if (points > 0 && commas > 0)
		return number.lastIndexOf(',') > number.lastIndexOf('.') ? ',' : '.';
	if (points === 0) return commas === 1 ? ',' : '.';
	return points === 1 ? '.' : ',';
}

function removeGroups(number: string, decimal: DecimalSeparator): string {
	if (decimal === ',') {
		return (GROUPED_BY_POINT.test(number) ? number.replaceAll('.', '') : number).replace(',', '.');
	}
	return GROUPED_BY_COMMA.test(number) ? number.replaceAll(',', '') : number;
}

export function parseChartNumber(text: string, fallback: DecimalSeparator): ParsedNumber {
	if (MISSING_MARKERS.has(text.trim().toLowerCase())) return { kind: 'value', value: null };
	const number = normalize(text);
	const plain = removeGroups(number, findDecimalSeparator(number) ?? fallback);
	if (!NUMBER.test(plain)) return { kind: 'invalid' };
	const value = Number(plain) + 0;
	return isChartValue(value) ? { kind: 'value', value } : { kind: 'invalid' };
}

export function formatChartInput(value: ChartValue, decimal: DecimalSeparator): string {
	return value === null ? '' : String(value).replace('.', decimal);
}
