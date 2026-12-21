// SPDX-License-Identifier: AGPL-3.0-only

import { localizedListFormat } from '#lib/i18n/formatting.ts';
import { getLocale } from '#lib/paraglide/runtime.js';
import { m } from '#lib/paraglide/messages.js';
import type { ApiFetch } from '#lib/api/client.ts';
import { loadCurrentArticle, type PublishedArticle } from '#lib/features/articles/api.ts';
import { loadArticleTranslations } from '#lib/features/articles/translations.ts';
import type { DraftApi } from '#lib/features/drafts/api.ts';
import { loadOwnDrafts, type DraftEntry } from '../drafts/draft-entries.ts';
import { describeLanguage } from '../drafts/languages.ts';
import type { LocalDrafts } from '../drafts/local-drafts.ts';
import { readMainLanguage } from './language-search.ts';

export interface TranslationServices {
	fetch: ApiFetch;
	api: DraftApi;
	local: LocalDrafts;
}

export interface TranslationStart {
	original: PublishedArticle;
	translatedLanguages: readonly string[];
	drafts: readonly DraftEntry[];
	hasUnpublishedChanges: boolean;
}

export type TranslationStartLoad =
	| { kind: 'ready'; start: TranslationStart }
	| { kind: 'language-required'; title: string }
	| { kind: 'signed-out' }
	| { kind: 'failed' };

const MAX_NAMED_LANGUAGES = 3;

export async function loadTranslationStart(
	articleId: string,
	{ fetch, api, local }: TranslationServices
): Promise<TranslationStartLoad> {
	const [article, translations, own] = await Promise.all([
		loadCurrentArticle(fetch, articleId),
		loadArticleTranslations(fetch, articleId),
		loadOwnDrafts(api, local)
	]);
	if (own.kind === 'signed-out') return own;
	if (!article.ok || !translations.ok || own.kind === 'failed') return { kind: 'failed' };
	const original = article.value;
	if (original.language === '') return { kind: 'language-required', title: original.title };
	return {
		kind: 'ready',
		start: {
			original,
			translatedLanguages: translations.value.versions
				.filter((version) => version.articleId !== original.id)
				.map(({ language }) => language),
			drafts: own.entries.filter(
				({ translation }) => translation?.source.articleId === original.id
			),
			hasUnpublishedChanges: own.entries.some(
				({ location }) => location.kind === 'article' && location.articleId === original.id
			)
		}
	};
}

const listFormat = localizedListFormat();

function joinNames(languages: readonly string[]): string {
	const names = languages.map(describeLanguage).sort((a, b) => a.localeCompare(b, getLocale()));
	return listFormat().format(names);
}

export function describeUnavailableLanguages(start: TranslationStart): ReadonlyMap<string, string> {
	return new Map([
		...start.translatedLanguages.map(
			(language) => [language, m.studio_translation_already_available()] as const
		),
		[start.original.language, m.studio_translation_original()]
	]);
}

export function describeTranslatedLanguages(languages: readonly string[]): string | undefined {
	if (languages.length === 0) return undefined;
	return languages.length > MAX_NAMED_LANGUAGES
		? m.studio_translation_available_in_count({ count: languages.length })
		: m.studio_translation_available_in_names({ names: joinNames(languages) });
}

export function describeRelatedLanguages(
	start: TranslationStart,
	chosen: string
): string | undefined {
	const related = [start.original.language, ...start.translatedLanguages].filter(
		(language) => readMainLanguage(language) === readMainLanguage(chosen)
	);
	return related.length === 0
		? undefined
		: m.studio_translation_related({
				names: joinNames(related),
				language: describeLanguage(chosen)
			});
}

export function listDraftsInLanguage(
	{ drafts }: TranslationStart,
	language: string
): readonly DraftEntry[] {
	return drafts.filter(({ translation }) => translation?.language === language);
}
