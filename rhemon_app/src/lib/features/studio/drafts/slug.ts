// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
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
	if (slug === '') return m.studio_failure_slug_required();
	if (slug.length > MAX_SLUG_LENGTH) return m.studio_media_failure_invalid_search();
	if (!SLUG_PATTERN.test(slug)) {
		return m.studio_slug_invalid_characters();
	}
	return isUuid(slug) || COMPACT_UUID_PATTERN.test(slug)
		? m.studio_slug_looks_like_id()
		: undefined;
}
