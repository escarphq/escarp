// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { findSlugProblem, suggestSlug } from './slug.ts';

describe('suggestSlug', () => {
	it.each([
		['Lake Baikal', 'lake-baikal'],
		['  Größe & Maß! ', 'grosse-mass'],
		['Café – Crème', 'cafe-creme'],
		['東京', ''],
		['It (film)', 'it-film']
	])('turns %j into %j', (title, slug) => {
		expect(suggestSlug(title)).toEqual({ slug, problem: undefined });
	});

	it.each(['It', 'PT-BR', 'Random'])('explains why it suggests nothing for %j', (title) => {
		const { slug, problem } = suggestSlug(title);
		expect(slug).toBe('');
		expect(problem).toContain(`“${title.toLowerCase()}” is reserved`);
	});

	it('never ends with a hyphen after shortening', () => {
		const { slug } = suggestSlug(`${'a'.repeat(99)} b`);
		expect(slug).toBe('a'.repeat(99));
	});
});

describe('findSlugProblem', () => {
	it('accepts what the API accepts', () => {
		expect(findSlugProblem('lake-baikal-2')).toBeUndefined();
	});

	it.each(['', 'Granite', 'a--b', '-a', 'a b', 'a'.repeat(101)])('rejects %j', (slug) => {
		expect(findSlugProblem(slug)).toBeDefined();
	});

	it.each(['random', 'und', 'de', 'pt-br', 'zh-hant'])(
		'rejects the reserved address %j',
		(slug) => {
			expect(findSlugProblem(slug)).toMatch(/reserved/);
		}
	);

	it('rejects article identifiers', () => {
		expect(findSlugProblem('0193f1a0-0000-7000-8000-000000000001')).toBeDefined();
	});
});
