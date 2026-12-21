// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { renderFormula } from '#lib/features/formulas/render-formula.ts';
import { insertSnippet, SNIPPET_GROUPS } from './snippets.ts';

function insert(marked: string, template: string): string {
	const start = marked.indexOf('|');
	const end = marked.lastIndexOf('|');
	const source = marked.replaceAll('|', '');
	const selection = { start, end: Math.max(start, end - 1) };
	const { text, caret } = insertSnippet(source, selection, template);
	const result = source.slice(0, selection.start) + text + source.slice(selection.end);
	return `${result.slice(0, caret)}|${result.slice(caret)}`;
}

describe('insertSnippet', () => {
	it.each([
		['a + |', '\\frac{#}{}', 'a + \\frac{|}{}'],
		['|a + b|', '\\frac{#}{}', '\\frac{a + b}{|}'],
		['|x|^2', '\\sqrt{#}', '\\sqrt{x}|^2'],
		['2|r', '\\pi', '2\\pi |r'],
		['2|^2', '\\pi', '2\\pi|^2'],
		['|abc|', '\\pi', '\\pi|']
	])('inserts into %s', (marked, template, expected) => {
		expect(insert(marked, template)).toBe(expected);
	});

	it('offers snippets that can all be rendered', () => {
		for (const { template, preview } of SNIPPET_GROUPS.flatMap(({ snippets }) => snippets)) {
			expect(renderFormula(preview, 'inline').problem).toBeUndefined();
			expect(renderFormula(`x${template.replace('#', 'y')}`, 'block').problem).toBeUndefined();
		}
	});
});
