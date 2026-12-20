// SPDX-License-Identifier: AGPL-3.0-only

import { formatLanguageName } from '#lib/features/documents/language-name.ts';
import type { ArticleVersion } from './api.ts';

export const DIRECT_VERSION_LIMIT = 6;

export interface AlternateVersion {
	language: string;
	path: string;
}

export interface NamedVersion extends ArticleVersion {
	ownName: string;
	localName: string;
}

export function nameVersion(version: ArticleVersion): NamedVersion {
	const localName = formatLanguageName(version.language);
	return { ...version, ownName: findOwnName(version.language) ?? localName, localName };
}

export function findInterfaceVersion<Version extends ArticleVersion>(
	versions: readonly Version[],
	locale: string
): Version | undefined {
	const exact = versions.find(({ language }) => language === locale);
	if (exact) return exact;
	const wanted = describeLanguage(locale);
	if (!wanted) return undefined;
	return versions
		.filter(({ language }) => isSameLanguage(describeLanguage(language), wanted))
		.sort((first, second) => compareTags(first.language, second.language))
		.at(0);
}

export function orderVersions(
	versions: readonly NamedVersion[],
	currentArticleId: string,
	locale: string
): NamedVersion[] {
	const current = versions.find(({ articleId }) => articleId === currentArticleId);
	const others = versions.filter((version) => version !== current);
	const preferred =
		current && findInterfaceVersion([current], locale)
			? undefined
			: findInterfaceVersion(others, locale);
	const collator = new Intl.Collator(locale);
	const rest = others
		.filter((version) => version !== preferred)
		.sort(
			(first, second) =>
				collator.compare(first.ownName, second.ownName) ||
				compareTags(first.language, second.language)
		);
	return [current, preferred, ...rest].filter((version) => version !== undefined);
}

export function matchesLanguageQuery(version: NamedVersion, query: string): boolean {
	const wanted = normalizeName(query);
	if (!wanted) return true;
	return [version.ownName, version.localName].some((name) => normalizeName(name).includes(wanted));
}

function normalizeName(name: string): string {
	return name.normalize('NFD').replaceAll(/\p{M}/gu, '').toLocaleLowerCase().trim();
}

function findOwnName(language: string): string | undefined {
	if (!language) return undefined;
	try {
		const name = new Intl.DisplayNames([language], { type: 'language', fallback: 'none' }).of(
			language
		);
		return name ? capitalize(name, language) : undefined;
	} catch {
		return undefined;
	}
}

function capitalize(name: string, language: string): string {
	return name.charAt(0).toLocaleUpperCase(language) + name.slice(1);
}

interface LanguageIdentity {
	language: string;
	script: string | undefined;
}

function describeLanguage(tag: string): LanguageIdentity | undefined {
	if (!tag) return undefined;
	try {
		const { language, script } = new Intl.Locale(tag).maximize();
		return { language, script };
	} catch {
		return undefined;
	}
}

function isSameLanguage(
	candidate: LanguageIdentity | undefined,
	wanted: LanguageIdentity
): boolean {
	return candidate?.language === wanted.language && candidate.script === wanted.script;
}

function compareTags(first: string, second: string): number {
	return first < second ? -1 : first > second ? 1 : 0;
}
