// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { findSourceProblem } from './find-source-problem.ts';
import type { MathElement, MathTree } from './math-tree.ts';
import { renderFormula } from './render-formula.ts';

const MAX_RENDER_MS = 1500;

const ALLOWED_ATTRIBUTES = new Set([
	'accent',
	'class',
	'columnspan',
	'depth',
	'displaystyle',
	'fence',
	'form',
	'height',
	'largeop',
	'linethickness',
	'lspace',
	'mathbackground',
	'mathcolor',
	'mathsize',
	'mathvariant',
	'maxsize',
	'minsize',
	'movablelimits',
	'notation',
	'rspace',
	'scriptlevel',
	'separator',
	'stretchy',
	'style',
	'symmetric',
	'voffset',
	'width'
]);

function listElements(trees: readonly MathTree[]): MathElement[] {
	return trees.flatMap((tree) =>
		typeof tree === 'string' ? [] : [tree, ...listElements(tree.children)]
	);
}

function readText(trees: readonly MathTree[]): string {
	return trees.map((tree) => (typeof tree === 'string' ? tree : readText(tree.children))).join('');
}

function renderChildren(tex: string): readonly MathTree[] {
	const { formula, problem } = renderFormula(tex, 'block');
	expect(problem).toBeUndefined();
	return formula?.children ?? [];
}

describe('renderFormula', () => {
	it('builds a plain MathML tree', () => {
		expect(renderFormula('\\frac{a}{2}', 'block').formula).toEqual({
			display: 'block',
			children: [
				{
					tag: 'mfrac',
					attributes: {},
					children: [
						{ tag: 'mi', attributes: {}, children: ['a'] },
						{ tag: 'mn', attributes: {}, children: ['2'] }
					]
				}
			]
		});
	});

	it.each([
		'\\sqrt[3]{x_1^2} \\le \\sum_{i=0}^{\\infty} \\int_0^1 f\\,dx',
		'\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}',
		'\\begin{cases} 1 & x > 0 \\\\ 0 & \\text{otherwise} \\end{cases}',
		'\\begin{align} a &= b \\\\ c &= d \\tag{1} \\end{align}',
		'\\ce{2H2 + O2 -> 2H2O}',
		'\\underbrace{a+b}_{n} \\overline{z} \\cancel{x} \\boxed{y} \\textcolor{red}{q}'
	])('renders %s with allowed attributes only', (tex) => {
		const elements = listElements(renderChildren(tex));

		expect(elements.length).toBeGreaterThan(3);
		for (const { attributes } of elements) {
			for (const name of Object.keys(attributes)) expect(ALLOWED_ATTRIBUTES).toContain(name);
		}
	});

	it.each([
		'\\href{javascript:alert(1)}{x}',
		'\\url{javascript:alert(1)}',
		'\\includegraphics{https://example.org/track.png}',
		'\\htmlData{onclick=alert(1)}{x}',
		'\\class{admin}{x}',
		'\\id{login}{x}',
		'\\style{position:fixed}{x}',
		'\\data{a=b}{x}',
		'\\ref{x}',
		'\\textcolor{red;position:fixed}{x}',
		'\\textcolor{url(https://example.org)}{x}',
		'\\def\\a{\\a}\\a',
		'\\newcommand{\\a}{\\a\\a}\\a',
		'\\global\\let\\frac\\sqrt',
		'\\verb\\a\\\\def\\b{pwned}\\b\\b',
		'\\verb|x|',
		'\\verb@x@',
		'\\pdv{f}{x}',
		'\\pdv*{f}{x}',
		'\\pdv{\\d ef\\b{pwned}\\b\\b}{x}',
		'\\pdv{x}{\\g def\\b{pwned}\\b}',
		'\\pdv{\\b egin{alignedat}{99999999999}a\\e nd{alignedat}}{x}',
		'\\pdv*{\\b egin{alignedat}{99999999999}a\\e nd{alignedat}}{x}',
		'\\expandafter\\set\\expandafter{\\dotsb x}',
		'\\noexpand\\frac',
		'\\TextOrMath{\\pu}{\\pu}{a}'
	])('refuses %s', (tex) => {
		expect(renderFormula(tex, 'block').problem).toBeDefined();
	});

	it('keeps markup in text as text and drops labels', () => {
		const children = renderChildren('\\label{location}\\text{<img src=x onerror=alert(1)>\u202e}');

		expect(readText(children).replaceAll('\u00a0', ' ')).toBe('<img src=x onerror=alert(1)>');
		expect(listElements(children).every(({ attributes }) => !('id' in attributes))).toBe(true);
	});

	it('limits huge sizes', () => {
		const [rule] = listElements(renderChildren('\\rule{99999999em}{99999999cm}'));

		expect(rule.attributes).toMatchObject({ width: '40em', height: '480pt' });
	});

	it.each([
		['nested braces', '{'.repeat(2400) + 'x' + '}'.repeat(2400)],
		['nested fractions', '\\frac{'.repeat(400) + 'x' + '}{y}'.repeat(400)],
		['nested overlaps', '\\mathllap{'.repeat(400) + 'x' + '}'.repeat(400)],
		['nested isotopes', '\\ce{^{'.repeat(300) + '}_{}A}'.repeat(300)],
		[
			'a table padded to millions of cells',
			'\\begin{matrix}' + '&'.repeat(2400) + '\\\\'.repeat(1200) + '\\end{matrix}'
		],
		['a long row of expansions', '\\implies'.repeat(620)]
	])('gives up on %s in time', (_, tex) => {
		const start = performance.now();

		expect(renderFormula(tex, 'block').problem).toEqual({ code: 'tooComplex' });
		expect(performance.now() - start).toBeLessThan(MAX_RENDER_MS);
	});

	it.each([
		['harpoons', '\\equilibriumRight{', '}', 45],
		['bordered matrices', '\\bordermatrix{a&b\\\\c&', '}', 45],
		['units', '\\pu{a//b//{', '}}', 20],
		['chemistry', '\\ce{\\{^2]', '}', 4],
		['units with commands', '\\pu{a//b//{\\hearts{1em}{', '}}}', 15],
		['reactions', '\\ce{A <=>>[', '] B}', 45]
	])('gives up on deeply nested %s', (_, open, close, depth) => {
		const tex = open.repeat(depth) + 'x' + close.repeat(depth);

		expect(renderFormula(tex, 'block').problem).toEqual({ code: 'tooComplex' });
	});

	it.each([
		'\\begin{alignat}{9999999999}a\\end{alignat}',
		'\\begin{alignat*}{9999999999}a\\end{alignat*}',
		'\\begin{alignedat}{9999999999}a\\end{alignedat}',
		'\\begin { alignat } { 9999999999 }a\\end{alignat}',
		'\\begin{alignat}{9e9}a\\end{alignat}',
		'\\begin{alignat}9a\\end{alignat}',
		'\\begin{alignat}{99999%\n99999}a\\end{alignat}',
		'\\begin{ali%\ngnat}{9999999999}a\\end{alignat}',
		'\\ce{\\begin{alignat}{9999999999}a\\end{alignat}}'
	])('refuses the column count in %j', (tex) => {
		expect(renderFormula(tex, 'block').problem?.code).toBe('syntax');
	});

	it('accepts small column counts', () => {
		const tex = '\\begin{alignat}{2} a &= b & c &= d \\end{alignat}';

		expect(renderFormula(tex, 'block').problem).toBeUndefined();
	});

	it.each([
		'\\pu{a//b//c//d}',
		`\\pu{${'/'.repeat(30)}}`,
		`\\ce{\\pu{${'a//'.repeat(20)}b}}`,
		`\\pu{\\right{}${'/'.repeat(31)}}`,
		`\\pu{\\end{}${'/'.repeat(31)}}`,
		`\\pu{${'a\\//\u0301'.repeat(10)}}`,
		`\\pu{${'/\u0301'.repeat(31)}}`,
		`\\pu{\\}${'/'.repeat(31)}}`,
		`\\pu{}\u0301${'/'.repeat(31)}}`
	])('refuses the slashes in %j', (tex) => {
		expect(renderFormula(tex, 'inline').problem).toEqual({ code: 'tooComplex' });
	});

	it.each(['\\odv*{\\pu}{x}{////////}', '\\pu a', '\\pu%\n{a}'])(
		'refuses the unit without its own braces in %j',
		(tex) => {
			expect(renderFormula(tex, 'inline').problem?.code).toBe('syntax');
		}
	);

	it.each([
		'\\pu{123 kJ//mol}',
		'\\pu{1.2e3 kg*m2/s2}',
		`${'\\pu{5 m/s} + '.repeat(20)}\\pu{3 J//(kg*K)}`,
		'\\pu{5 m} = a/b/c/d/e/f',
		'\\ce{A ->[\\ce{H2O}][\\pu{5 kJ//mol}] B} + \\ce{C}'
	])('renders the units in %s', (tex) => {
		expect(renderFormula(tex, 'block').problem).toBeUndefined();
	});

	it.each([
		['{', '}'],
		['{}%}\n{', '}'],
		['{}\u0301{', '}'],
		['\\begin{matrix}', '\\end{matrix}'],
		['\\left(', '\\right)']
	])('limits how deep %j is nested', (open, close) => {
		const nest = (depth: number) => open.repeat(depth) + 'x' + close.repeat(depth);

		expect(findSourceProblem(nest(20), 'block')).toBeUndefined();
		expect(findSourceProblem(nest(51), 'block')).toEqual({ code: 'tooComplex' });
	});

	it.each(['{\\end\\end}', '{\\right\\right}', '\\left.\\end\\right.'])(
		'does not let %s hide nested commands',
		(hidden) => {
			for (const open of ['{', '\\begin{matrix}', '\\left(']) {
				expect(findSourceProblem(`${open}${hidden}`.repeat(51), 'block')).toEqual({
					code: 'tooComplex'
				});
			}
		}
	);

	it('keeps elements out of token elements', () => {
		const elements = listElements(renderChildren('\\mathop{\\frac12}\\stackrel{\\frac12}{=}'));

		expect(elements.some(({ tag }) => tag === 'mfrac')).toBe(true);
		for (const { tag, children } of elements) {
			if (['mi', 'mn', 'mo', 'ms', 'mtext'].includes(tag)) {
				expect(children.every((child) => typeof child === 'string')).toBe(true);
			}
		}
	});

	it.each([
		['', { code: 'empty' }],
		['x'.repeat(5001), { code: 'tooLong' }],
		['\\frac{a', { code: 'unfinished' }],
		['a+\\foo{x}', { code: 'unknownCommand', command: '\\foo', position: 2 }],
		['a_b_c', { code: 'doubleScript', position: 3 }],
		['a}', { code: 'syntax', position: 1 }],
		['x\\def\\y{z}', { code: 'definition', command: '\\def', position: 1 }],
		['\\class{a}{x}', { code: 'unsupported', command: '\\class' }]
	])('explains why %j fails', (tex, problem) => {
		expect(renderFormula(tex, 'block')).toEqual({ problem });
	});

	it('allows longer formulas as blocks than inline', () => {
		const tex = 'x'.repeat(2001);

		expect(renderFormula(tex, 'inline').problem).toEqual({ code: 'tooLong' });
		expect(renderFormula(tex, 'block').problem).toBeUndefined();
	});
});
