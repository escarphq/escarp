// SPDX-License-Identifier: AGPL-3.0-only

import { isUuid } from '#lib/features/articles/api.ts';
import {
	CONTENT_LANGUAGES,
	UNDETERMINED_LANGUAGE
} from '#lib/features/documents/content-languages.ts';

const MAX_SLUG_LENGTH = 100;
const SLUG_PATTERN = /^[a-z0-9]+(-[a-z0-9]+)*$/;
const RESERVED_SLUGS: ReadonlySet<string> = new Set(
	['random', UNDETERMINED_LANGUAGE, ...CONTENT_LANGUAGES].map((slug) => slug.toLowerCase())
);

const TRANSLITERATIONS: Readonly<Record<string, string>> = {
	ß: 'ss',
	æ: 'ae',
	ø: 'o',
	œ: 'oe',
	ł: 'l',
	đ: 'd',
	ð: 'd',
	þ: 'th'
};

export function suggestSlug(title: string): string {
	const slug = title
		.toLowerCase()
		.replace(/[ßæøœłđðþ]/g, (letter) => TRANSLITERATIONS[letter])
		.normalize('NFKD')
		.replace(/\p{Mark}/gu, '')
		.replace(/[^a-z0-9]+/g, '-')
		.slice(0, MAX_SLUG_LENGTH)
		.replace(/^-+|-+$/g, '');
	return RESERVED_SLUGS.has(slug) ? '' : slug;
}

export function findReservedSlugProblem(slug: string): string | undefined {
	return RESERVED_SLUGS.has(slug)
		? 'This address is reserved. Use a more specific one.'
		: undefined;
}

export function findSlugProblem(slug: string): string | undefined {
	if (slug === '') return 'Enter an address for the article.';
	if (slug.length > MAX_SLUG_LENGTH) return 'Use at most 100 characters.';
	if (!SLUG_PATTERN.test(slug)) {
		return 'Use lowercase letters, digits and single hyphens between them.';
	}
	if (isUuid(slug)) return 'An address must not look like an article ID.';
	return findReservedSlugProblem(slug);
}
