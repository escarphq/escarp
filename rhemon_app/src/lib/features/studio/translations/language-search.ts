// SPDX-License-Identifier: AGPL-3.0-only

import { getLocale } from '#lib/paraglide/runtime.js';
import { CONTENT_LANGUAGES } from '#lib/features/documents/content-languages.ts';
import { describeLanguage } from '../drafts/languages.ts';

export interface LanguageEntry {
	code: string;
	name: string;
	nativeName: string | undefined;
}

const COMBINING_MARKS = /\p{M}/gu;

let entries: readonly LanguageEntry[] | undefined;

export function readMainLanguage(code: string): string {
	return code.split('-')[0];
}

function normalize(text: string): string {
	return text.normalize('NFD').replace(COMBINING_MARKS, '').toLowerCase().trim();
}

function findNativeName(code: string): string | undefined {
	const names = new Intl.DisplayNames([code], { type: 'language', fallback: 'none' });
	const supported = readMainLanguage(names.resolvedOptions().locale) === readMainLanguage(code);
	return supported ? names.of(code) : undefined;
}

function compareEntries(a: LanguageEntry, b: LanguageEntry): number {
	const mainA = readMainLanguage(a.code);
	const mainB = readMainLanguage(b.code);
	if (mainA !== mainB) {
		return describeLanguage(mainA).localeCompare(describeLanguage(mainB), getLocale());
	}
	if (a.code === mainA) return -1;
	if (b.code === mainB) return 1;
	return a.name.localeCompare(b.name, getLocale());
}

export function listLanguageEntries(): readonly LanguageEntry[] {
	entries ??= CONTENT_LANGUAGES.map((code) => ({
		code,
		name: describeLanguage(code),
		nativeName: findNativeName(code)
	})).sort(compareEntries);
	return entries;
}

function rankMatch({ code, name, nativeName = '' }: LanguageEntry, query: string): number {
	const tag = code.toLowerCase();
	const names = [normalize(name), normalize(nativeName)];
	if (tag === query || names.includes(query)) return 0;
	if (tag.startsWith(`${query}-`)) return 1;
	if (names.some((candidate) => candidate.startsWith(query))) return 2;
	return names.some((candidate) => candidate.includes(query)) ? 3 : Infinity;
}

export function searchLanguages(search: string): readonly LanguageEntry[] {
	const query = normalize(search);
	if (query === '') return listLanguageEntries();
	return listLanguageEntries()
		.map((entry) => ({ entry, rank: rankMatch(entry, query) }))
		.filter(({ rank }) => rank !== Infinity)
		.sort((a, b) => a.rank - b.rank)
		.map(({ entry }) => entry);
}
