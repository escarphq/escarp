// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { ArticleVersion } from './api.ts';
import {
	findInterfaceVersion,
	matchesLanguageQuery,
	nameVersion,
	orderVersions
} from './language-versions.ts';

function createVersion(language: string): ArticleVersion {
	return { articleId: `id-${language}`, language, slug: 'granite', title: 'Granite' };
}

function listLanguages(versions: readonly ArticleVersion[]): string[] {
	return versions.map(({ language }) => language);
}

describe('nameVersion', () => {
	it.each([
		['de', 'Deutsch', 'German'],
		['fr', 'Français', 'French'],
		['pt-BR', 'Português (Brasil)', 'Brazilian Portuguese']
	])('names %s in its own language and in the interface language', (tag, own, local) => {
		expect(nameVersion(createVersion(tag))).toMatchObject({ ownName: own, localName: local });
	});
});

describe('findInterfaceVersion', () => {
	it('prefers the exact interface language', () => {
		const versions = ['de-AT', 'de', 'en'].map(createVersion);

		expect(findInterfaceVersion(versions, 'de')?.language).toBe('de');
	});

	it('falls back to a regional variant of the same language', () => {
		const versions = ['en-US', 'en-GB', 'fr'].map(createVersion);

		expect(findInterfaceVersion(versions, 'en')?.language).toBe('en-GB');
	});

	it.each([
		[['zh-Hant'], 'zh'],
		[['sr-Latn'], 'sr'],
		[['fr', 'und'], 'de']
	])('does not treat %j as the interface language %s', (languages, locale) => {
		expect(findInterfaceVersion(languages.map(createVersion), locale)).toBeUndefined();
	});
});

describe('orderVersions', () => {
	const versions = ['de', 'en-GB', 'es', 'fr', 'ja', 'ca', 'cs'].map((tag) =>
		nameVersion(createVersion(tag))
	);

	it('lists the current article, then the interface language, then by own name', () => {
		expect(listLanguages(orderVersions(versions, 'id-fr', 'de'))).toEqual([
			'fr',
			'de',
			'en-GB',
			'ca',
			'cs',
			'es',
			'ja'
		]);
	});

	it('does not repeat the current article when it is in the interface language', () => {
		expect(listLanguages(orderVersions(versions, 'id-de', 'de'))).toEqual([
			'de',
			'en-GB',
			'ca',
			'cs',
			'es',
			'fr',
			'ja'
		]);
	});

	it('keeps regional variants in order when the current article matches the interface language', () => {
		const regional = ['en', 'en-GB', 'en-US', 'de'].map((tag) => nameVersion(createVersion(tag)));
		expect(listLanguages(orderVersions(regional, 'id-en', 'en'))).toEqual([
			'en',
			'en-US',
			'en-GB',
			'de'
		]);
	});
});

describe('matchesLanguageQuery', () => {
	const spanish = nameVersion(createVersion('es'));

	it.each(['span', 'ESPAÑ', 'espan', '  ', 'Spanish'])('finds Spanish for %j', (query) => {
		expect(matchesLanguageQuery(spanish, query)).toBe(true);
	});

	it.each(['german', 'es-'])('does not find Spanish for %j', (query) => {
		expect(matchesLanguageQuery(spanish, query)).toBe(false);
	});
});
