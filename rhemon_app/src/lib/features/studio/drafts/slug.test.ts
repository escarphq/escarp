// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { findSlugProblem, suggestSlug } from './slug.ts';

describe('suggestSlug', () => {
	it.each([
		['Lake Baikal', 'lake-baikal'],
		['  Größe & Maß! ', 'grosse-mass'],
		['Café – Crème', 'cafe-creme'],
		['東京', ''],
		['It (film)', 'it-film'],
		['It', 'it'],
		['Random', 'random']
	])('turns %j into %j', (title, slug) => {
		expect(suggestSlug(title)).toBe(slug);
	});

	it('never ends with a hyphen after shortening', () => {
		expect(suggestSlug(`${'a'.repeat(99)} b`)).toBe('a'.repeat(99));
	});
});

describe('findSlugProblem', () => {
	it.each(['lake-baikal-2', 'war', 'de', 'random'])('accepts %j as the API does', (slug) => {
		expect(findSlugProblem(slug)).toBeUndefined();
	});

	it.each(['', 'Granite', 'a--b', '-a', 'a b', 'a'.repeat(101)])('rejects %j', (slug) => {
		expect(findSlugProblem(slug)).toBeDefined();
	});

	it('rejects article identifiers', () => {
		expect(findSlugProblem('0193f1a0-0000-7000-8000-000000000001')).toBeDefined();
		expect(findSlugProblem('0193f1a0000070008000000000000001')).toBeDefined();
	});
});
