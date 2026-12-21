// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import {
	listKnownBlocks,
	listKnownInlines,
	listKnownMarks,
	resolveLinkHref,
	toPlainText
} from './content.ts';

describe('listKnownInlines', () => {
	it('drops unknown inline types and keeps known ones in order', () => {
		const inlines = listKnownInlines([
			{ type: 'text', text: 'Before ' },
			{ type: 'formula', latex: 'x^2' },
			{ type: 'citation', id: 'citation', sources: ['source', 42], locator: 'p. 4' },
			'text',
			null,
			{ type: 'text', text: 7 }
		]);

		expect(inlines).toEqual([
			{ type: 'text', text: 'Before ', marks: [] },
			{ type: 'citation', sources: ['source'], locator: 'p. 4' }
		]);
	});

	it('tolerates content that is not an array', () => {
		expect(listKnownInlines(undefined)).toEqual([]);
		expect(listKnownInlines({ type: 'text', text: 'Single' })).toEqual([]);
	});
});

describe('listKnownMarks', () => {
	it('keeps the text of unknown marks without applying them', () => {
		const [inline] = listKnownInlines([
			{
				type: 'text',
				text: 'Marked',
				marks: [{ type: 'highlight', color: '#ffff00' }, { type: 'strong' }]
			}
		]);

		expect(inline).toEqual({ type: 'text', text: 'Marked', marks: [{ type: 'strong' }] });
	});

	it('drops links with unsafe schemes and nested links', () => {
		expect(
			listKnownMarks([
				{ type: 'link', href: 'javascript:alert(1)' },
				{ type: 'link', href: ' https://example.org/a' },
				{ type: 'link', href: 'https://example.org/b' }
			])
		).toEqual([{ type: 'link', href: 'https://example.org/a' }]);
	});
});

describe('resolveLinkHref', () => {
	it('accepts only http, https and mailto links', () => {
		expect(resolveLinkHref('https://example.org')).toBe('https://example.org/');
		expect(resolveLinkHref('mailto:editor@example.org')).toBe('mailto:editor@example.org');
		expect(resolveLinkHref('java\tscript:alert(1)')).toBeUndefined();
		expect(resolveLinkHref('data:text/html,hello')).toBeUndefined();
		expect(resolveLinkHref('/relative')).toBeUndefined();
		expect(resolveLinkHref(42)).toBeUndefined();
	});
});

describe('listKnownBlocks', () => {
	it('keeps paragraphs, quotes and lists and drops unknown blocks', () => {
		const blocks = listKnownBlocks([
			{ id: 'paragraph', type: 'paragraph', content: [] },
			{ id: 'verse', type: 'verse', content: [] },
			{ id: 'quote', type: 'quote', content: ['y'], attribution: ['z'] },
			{ id: 'list', type: 'list', ordered: true, items: [{ id: 'item', content: ['x'] }, 3] }
		]);

		expect(blocks).toEqual([
			{ type: 'paragraph', content: [] },
			{ type: 'quote', content: ['y'], attribution: ['z'] },
			{ type: 'list', ordered: true, items: [['x']] }
		]);
	});
});

describe('toPlainText', () => {
	it('joins text runs and skips citations', () => {
		expect(
			toPlainText([
				{ type: 'text', text: 'Lake ' },
				{ type: 'citation', id: 'c', sources: ['s'] },
				{ type: 'text', text: 'Baikal', marks: [{ type: 'emphasis' }] }
			])
		).toBe('Lake Baikal');
	});

	it('trims surrounding whitespace like the core title', () => {
		expect(
			toPlainText([
				{ type: 'text', text: '  The ' },
				{ type: 'text', text: 'Rhemon' },
				{ type: 'text', text: ' Project ' }
			])
		).toBe('The Rhemon Project');
	});
});
