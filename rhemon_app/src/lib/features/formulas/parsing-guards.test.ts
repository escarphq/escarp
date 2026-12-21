// SPDX-License-Identifier: AGPL-3.0-only

import temml from 'temml';
import { describe, expect, it } from 'vitest';
import { createParsingGuards } from './parsing-guards.ts';

function parse(tex: string): unknown {
	return temml.__parse(tex, {
		displayMode: true,
		throwOnError: true,
		macros: createParsingGuards()
	});
}

describe('parsing guards', () => {
	it.each([
		['\\pdv{\\d ef\\b{x}\\b}{x}', 'definition'],
		['\\pdv{x}{\\n ewcommand{\\b}{x}}', 'definition'],
		['\\gdef\\b{x}', 'definition'],
		['\\pdv{\\b egin{alignedat}{99999999999}a\\e nd{alignedat}}{x}', 'syntax'],
		['\\begin{alignat}{ 9 9 9 }a\\end{alignat}', 'syntax'],
		['\\begin{alignat}9a\\end{alignat}', 'syntax']
	])('stop %s while it is parsed', (tex, code) => {
		expect(() => parse(tex)).toThrow(code);
	});

	it.each([
		'\\begin{align} a &= b \\tag{1} \\\\ c &= d \\nonumber \\end{align}',
		'\\begin{alignat}{2} a &= b & c &= d \\end{alignat}',
		'\\sum_{\\substack{i\\\\j}} x \\tag{2}'
	])('let %s through', (tex) => {
		expect(parse(tex)).toBeDefined();
	});
});
