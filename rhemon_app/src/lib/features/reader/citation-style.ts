// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import type { CslDate, CslItem, CslName } from '#lib/features/documents/types.ts';

export type CitationSegment =
	| { kind: 'text'; text: string }
	| { kind: 'title'; text: string }
	| { kind: 'link'; text: string; href: string };

type Sentence = CitationSegment[];

const DOI_RESOLVER = 'https://doi.org/';
const DOI_PREFIX_PATTERN = /^(?:https?:\/\/(?:dx\.)?doi\.org\/|doi:)/i;
const WEB_PROTOCOLS: ReadonlySet<string> = new Set(['http:', 'https:']);
const SENTENCE_END_PATTERN = /[.?!]$/;
const NAME_SEPARATOR = '; ';

function readText(value: unknown): string | undefined {
	if (typeof value === 'number' && Number.isFinite(value)) return String(value);
	if (typeof value !== 'string') return undefined;
	const text = value.trim();
	return text === '' ? undefined : text;
}

function formatName(name: CslName): string | undefined {
	const literal = readText(name.literal);
	if (literal) return literal;
	const family = readText(name.family);
	const given = readText(name.given);
	if (family && given) return `${family}, ${given}`;
	return family ?? given;
}

function formatNames(names: unknown): string | undefined {
	if (!Array.isArray(names)) return undefined;
	const formatted = names
		.filter((name): name is CslName => typeof name === 'object' && name !== null)
		.map(formatName)
		.filter((name): name is string => name !== undefined);
	return formatted.length > 0 ? formatted.join(NAME_SEPARATOR) : undefined;
}

function countNames(names: unknown): number {
	return Array.isArray(names) ? names.length : 0;
}

function formatContributors(item: CslItem): string | undefined {
	const authors = formatNames(item.author);
	if (authors) return authors;
	const editors = formatNames(item.editor);
	if (!editors) return undefined;
	return countNames(item.editor) > 1
		? m.reader_source_editors({ names: editors })
		: m.reader_source_editor({ names: editors });
}

function readDateParts(date: CslDate | undefined): number[] {
	const parts: unknown = date?.['date-parts']?.[0];
	if (!Array.isArray(parts)) return [];
	const numbers: number[] = [];
	for (const part of parts) {
		const number = Number(part);
		if (!Number.isInteger(number)) break;
		numbers.push(number);
	}
	return numbers;
}

function formatYear(date: CslDate | undefined): string | undefined {
	const [year] = readDateParts(date);
	if (year !== undefined) return String(year);
	return readText(date?.literal) ?? readText(date?.raw);
}

function formatIsoDate(date: CslDate | undefined): string | undefined {
	const parts = readDateParts(date);
	if (parts.length === 0) return readText(date?.literal) ?? readText(date?.raw);
	const [year, ...rest] = parts.slice(0, 3);
	return [String(year), ...rest.map((part) => String(part).padStart(2, '0'))].join('-');
}

function formatTitle(item: CslItem, hasContainer: boolean): CitationSegment | undefined {
	const title = readText(item.title);
	if (!title) return undefined;
	return hasContainer
		? { kind: 'text', text: m.reader_source_quoted_title({ title }) }
		: { kind: 'title', text: title };
}

function formatContainer(item: CslItem): Sentence {
	const container = readText(item['container-title']);
	const volume = readText(item.volume);
	const issue = readText(item.issue);
	const page = readText(item.page);
	const volumeText = [volume, issue && `(${issue})`].filter(Boolean).join('');
	const details = [volumeText, page].filter(Boolean).join(', ');
	if (!container) return details ? [{ kind: 'text', text: details }] : [];
	if (!details) return [{ kind: 'title', text: container }];
	return [
		{ kind: 'title', text: container },
		{ kind: 'text', text: `, ${details}` }
	];
}

function formatPublisher(item: CslItem): Sentence {
	const publisher = readText(item.publisher);
	if (!publisher) return [];
	const place = readText(item['publisher-place']);
	return [{ kind: 'text', text: place ? `${place}: ${publisher}` : publisher }];
}

function resolveDoiHref(doi: string): string {
	return `${DOI_RESOLVER}${doi.replace(DOI_PREFIX_PATTERN, '')}`;
}

function resolveWebHref(url: string): string | undefined {
	try {
		const parsed = new URL(url);
		return WEB_PROTOCOLS.has(parsed.protocol) ? parsed.href : undefined;
	} catch {
		return undefined;
	}
}

function formatLocation(item: CslItem): Sentence {
	const doi = readText(item.DOI);
	if (doi) {
		const href = resolveDoiHref(doi);
		return [{ kind: 'link', text: href, href }];
	}
	const url = readText(item.URL);
	if (!url) return [];
	const href = resolveWebHref(url);
	const location: Sentence = [
		href ? { kind: 'link', text: url, href } : { kind: 'text', text: url }
	];
	const accessed = formatIsoDate(item.accessed);
	if (accessed)
		location.push({ kind: 'text', text: ` (${m.reader_source_accessed({ date: accessed })})` });
	return location;
}

function formatLead(item: CslItem, title: CitationSegment | undefined): Sentence {
	const contributors = formatContributors(item);
	const year = formatYear(item.issued);
	const yearText = year ? ` (${year})` : '';
	if (contributors) return [{ kind: 'text', text: `${contributors}${yearText}` }];
	if (!title) return year ? [{ kind: 'text', text: year }] : [];
	return yearText ? [title, { kind: 'text', text: yearText }] : [title];
}

function endsSentence(sentence: Sentence): boolean {
	const last = sentence.at(-1);
	return last !== undefined && last.kind !== 'link' && SENTENCE_END_PATTERN.test(last.text);
}

function joinSentences(sentences: Sentence[]): CitationSegment[] {
	const segments: CitationSegment[] = [];
	for (const sentence of sentences.filter((candidate) => candidate.length > 0)) {
		if (segments.length > 0) segments.push({ kind: 'text', text: ' ' });
		segments.push(...sentence);
		if (!endsSentence(sentence)) segments.push({ kind: 'text', text: '.' });
	}
	return segments;
}

export function formatCitation(item: CslItem): CitationSegment[] {
	const hasContainer = readText(item['container-title']) !== undefined;
	const title = formatTitle(item, hasContainer);
	const hasContributors = formatContributors(item) !== undefined;
	return joinSentences([
		formatLead(item, title),
		hasContributors && title ? [title] : [],
		formatContainer(item),
		formatPublisher(item),
		formatLocation(item)
	]);
}
