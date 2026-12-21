// SPDX-License-Identifier: AGPL-3.0-only

import { MAX_CSL_ITEM_BYTES } from '#lib/features/documents/limits.ts';
import { collapseControlCharacters } from '#lib/features/documents/plain-text.ts';
import type { CslDate, CslItem, CslName } from '#lib/features/documents/types.ts';

export type SourceField =
	| 'title'
	| 'authors'
	| 'container'
	| 'publisher'
	| 'place'
	| 'edition'
	| 'issued'
	| 'volume'
	| 'issue'
	| 'page'
	| 'url'
	| 'doi'
	| 'isbn'
	| 'accessed';

export type SourceFormValues = Record<SourceField, string>;

export type SourceProblem =
	'title-missing' | 'date-invalid' | 'url-invalid' | 'doi-invalid' | 'isbn-invalid' | 'too-large';

export type SourceProblems = Partial<Record<SourceField, SourceProblem>>;

export type SourceType = 'webpage' | 'book' | 'article-journal' | 'article-newspaper';

type TextProperty =
	| 'title'
	| 'container-title'
	| 'publisher'
	| 'publisher-place'
	| 'edition'
	| 'volume'
	| 'issue'
	| 'page'
	| 'URL'
	| 'DOI'
	| 'ISBN';

const TEXT_PROPERTIES: Readonly<Partial<Record<SourceField, TextProperty>>> = {
	title: 'title',
	container: 'container-title',
	publisher: 'publisher',
	place: 'publisher-place',
	edition: 'edition',
	volume: 'volume',
	issue: 'issue',
	page: 'page',
	url: 'URL',
	doi: 'DOI',
	isbn: 'ISBN'
};

export const SOURCE_TYPES: readonly SourceType[] = [
	'webpage',
	'book',
	'article-journal',
	'article-newspaper'
];

const FIELDS_BY_TYPE: Readonly<Record<SourceType, readonly SourceField[]>> = {
	webpage: ['url', 'title', 'authors', 'container', 'issued', 'accessed'],
	book: ['title', 'authors', 'publisher', 'place', 'issued', 'edition', 'isbn', 'doi', 'url'],
	'article-journal': [
		'title',
		'authors',
		'container',
		'volume',
		'issue',
		'page',
		'issued',
		'doi',
		'url'
	],
	'article-newspaper': ['title', 'authors', 'container', 'issued', 'page', 'url', 'accessed']
};

const EVERY_FIELD: readonly SourceField[] = [
	'title',
	'authors',
	'container',
	'publisher',
	'place',
	'edition',
	'volume',
	'issue',
	'page',
	'issued',
	'isbn',
	'doi',
	'url',
	'accessed'
];

export const MAX_SOURCE_FIELD_LENGTH = 2000;
const NAME_SEPARATOR = ',';
const DATE_PATTERN = /^(\d{4})(?:-(\d{1,2})(?:-(\d{1,2}))?)?$/;
const MONTHS_PER_YEAR = 12;
const WEB_PROTOCOLS: ReadonlySet<string> = new Set(['http:', 'https:']);
const DOI_PREFIX_PATTERN = /^(?:https?:\/\/(?:dx\.)?doi\.org\/|doi:\s*)/i;
const DOI_PATTERN = /^10\.\d{4,9}\/\S+$/;
const ISBN_SEPARATORS = /[\s-]/g;
const ISBN_PATTERN = /^(?:\d{9}[\dX]|\d{13})$/i;

export function isSourceType(type: string | undefined): type is SourceType {
	return SOURCE_TYPES.some((candidate) => candidate === type);
}

export function listSourceFields(type: string): readonly SourceField[] {
	return isSourceType(type) ? FIELDS_BY_TYPE[type] : EVERY_FIELD;
}

function readText(value: unknown): string {
	if (typeof value === 'number') return String(value);
	return typeof value === 'string' ? value : '';
}

function listNames(names: unknown): CslName[] {
	if (!Array.isArray(names)) return [];
	return names.filter((name): name is CslName => typeof name === 'object' && name !== null);
}

function formatName(name: CslName): string {
	const family = readText(name.family);
	const given = readText(name.given);
	if (family && given) return `${family}, ${given}`;
	return readText(name.literal) || family || given;
}

function readDateParts(date: CslDate | undefined): string {
	const parts: unknown = date?.['date-parts']?.[0];
	if (!Array.isArray(parts) || parts.length === 0) return '';
	return parts.map((part, index) => String(part).padStart(index === 0 ? 1 : 2, '0')).join('-');
}

function formatDate(date: CslDate | undefined): string {
	return readDateParts(date) || readText(date?.literal) || readText(date?.raw);
}

export function readSourceForm(item: CslItem): SourceFormValues {
	const text = (field: SourceField) => {
		const property = TEXT_PROPERTIES[field];
		return property ? readText(item[property]) : '';
	};
	return {
		title: text('title'),
		authors: listNames(item.author).map(formatName).join('\n'),
		container: text('container'),
		publisher: text('publisher'),
		place: text('place'),
		edition: text('edition'),
		issued: formatDate(item.issued),
		volume: text('volume'),
		issue: text('issue'),
		page: text('page'),
		url: text('url'),
		doi: text('doi'),
		isbn: text('isbn'),
		accessed: formatDate(item.accessed)
	};
}

function parseName(line: string): CslName {
	const separator = line.indexOf(NAME_SEPARATOR);
	if (separator === -1) return { literal: line };
	const family = line.slice(0, separator).trim();
	const given = line.slice(separator + 1).trim();
	return family && given ? { family, given } : { literal: family || given };
}

function parseNames(text: string, original: readonly CslName[]): CslName[] {
	const known = new Map(original.map((name) => [formatName(name), name]));
	return text
		.split('\n')
		.map((line) => collapseControlCharacters(line).trim())
		.filter((line) => line !== '')
		.map((line) => known.get(line) ?? parseName(line));
}

function countDays(year: number, month: number): number {
	return new Date(Date.UTC(year, month, 0)).getUTCDate();
}

function parseDate(text: string): CslDate | undefined {
	const match = DATE_PATTERN.exec(text);
	if (!match) return { literal: text };
	const parts = match.slice(1).flatMap((part) => (part === undefined ? [] : [Number(part)]));
	const [year, month, day] = parts;
	if (month !== undefined && (month < 1 || month > MONTHS_PER_YEAR)) return undefined;
	if (day !== undefined && (day < 1 || day > countDays(year, month))) return undefined;
	return { 'date-parts': [parts] };
}

function isWebAddress(text: string): boolean {
	try {
		return WEB_PROTOCOLS.has(new URL(text).protocol);
	} catch {
		return false;
	}
}

function normalizeDoi(text: string): string {
	return text.replace(DOI_PREFIX_PATTERN, '');
}

function cleanField(field: SourceField, value: string): string {
	const text = field === 'authors' ? value.trim() : collapseControlCharacters(value).trim();
	return field === 'doi' ? normalizeDoi(text) : text;
}

const FIELD_CHECKS: Readonly<
	Partial<Record<SourceField, (value: string) => SourceProblem | undefined>>
> = {
	issued: (value) => (parseDate(value) ? undefined : 'date-invalid'),
	accessed: (value) => (parseDate(value) ? undefined : 'date-invalid'),
	url: (value) => (isWebAddress(value) ? undefined : 'url-invalid'),
	doi: (value) => (DOI_PATTERN.test(value) ? undefined : 'doi-invalid'),
	isbn: (value) =>
		ISBN_PATTERN.test(value.replace(ISBN_SEPARATORS, '')) ? undefined : 'isbn-invalid'
};

function listChangedFields(
	type: string,
	initial: SourceFormValues,
	values: SourceFormValues
): SourceField[] {
	return listSourceFields(type).filter((field) => values[field] !== initial[field]);
}

export function applySourceForm(item: CslItem, type: string, values: SourceFormValues): CslItem {
	const next: CslItem = { ...item, type };
	for (const field of listChangedFields(type, readSourceForm(item), values)) {
		const text = cleanField(field, values[field]);
		if (field === 'authors') {
			const names = parseNames(text, listNames(item.author));
			if (names.length > 0) next.author = names;
			else delete next.author;
		} else if (field === 'issued' || field === 'accessed') {
			const date = text === '' ? undefined : parseDate(text);
			if (date) next[field] = date;
			else delete next[field];
		} else {
			const property = TEXT_PROPERTIES[field];
			if (!property) continue;
			if (text === '') delete next[property];
			else next[property] = text;
		}
	}
	return next;
}

export function findSourceProblems(
	item: CslItem,
	type: string,
	values: SourceFormValues
): SourceProblems {
	const problems: SourceProblems = {};
	for (const field of listChangedFields(type, readSourceForm(item), values)) {
		const text = cleanField(field, values[field]);
		const problem = text === '' ? undefined : FIELD_CHECKS[field]?.(text);
		if (problem) problems[field] = problem;
	}
	if (values.title.trim() === '') problems.title = 'title-missing';
	const size = new TextEncoder().encode(
		JSON.stringify(applySourceForm(item, type, values))
	).byteLength;
	if (size > MAX_CSL_ITEM_BYTES) problems.title ??= 'too-large';
	return problems;
}

export function createSourceItem(type: SourceType, today: Date): CslItem {
	if (type !== 'webpage') return { type };
	const parts = [today.getFullYear(), today.getMonth() + 1, today.getDate()];
	return { type, accessed: { 'date-parts': [parts] } };
}
