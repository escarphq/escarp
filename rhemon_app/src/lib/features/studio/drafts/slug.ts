// SPDX-License-Identifier: AGPL-3.0-only

import { isUuid } from '#lib/features/articles/api.ts';

const MAX_SLUG_LENGTH = 100;
const SLUG_PATTERN = /^[a-z0-9]+(-[a-z0-9]+)*$/;
const COMPACT_UUID_PATTERN = /^[0-9a-f]{32}$/;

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
	return title
		.toLowerCase()
		.replace(/[ßæøœłđðþ]/g, (letter) => TRANSLITERATIONS[letter])
		.normalize('NFKD')
		.replace(/\p{Mark}/gu, '')
		.replace(/[^a-z0-9]+/g, '-')
		.slice(0, MAX_SLUG_LENGTH)
		.replace(/^-+|-+$/g, '');
}

export function findSlugProblem(slug: string): string | undefined {
	if (slug === '') return 'Enter an address for the article.';
	if (slug.length > MAX_SLUG_LENGTH) return 'Use at most 100 characters.';
	if (!SLUG_PATTERN.test(slug)) {
		return 'Use lowercase letters, digits and single hyphens between them.';
	}
	return isUuid(slug) || COMPACT_UUID_PATTERN.test(slug)
		? 'An address must not look like an article ID.'
		: undefined;
}
