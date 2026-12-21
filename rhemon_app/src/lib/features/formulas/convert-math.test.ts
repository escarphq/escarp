// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { convertMathChildren } from './convert-math.ts';
import { UnrenderableFormulaError } from './formula-problem.ts';

function convert(child: unknown) {
	return convertMathChildren({ type: 'math', children: [child] });
}

describe('convertMathChildren', () => {
	it('drops attributes, classes and styles outside the allowlist', () => {
		const element = {
			type: 'mi',
			attributes: {
				href: 'javascript:alert(1)',
				'xlink:href': 'https://example.org',
				onclick: 'alert(1)',
				id: 'login',
				mathvariant: 'normal',
				mathcolor: 'red;x',
				width: 'calc(1em)'
			},
			classes: ['admin', 'tml-left'],
			style: {
				color: '#ff0000',
				backgroundImage: 'url(https://example.org)',
				position: 'fixed',
				paddingLeft: '1em;position:fixed',
				border: '1px solid url(x)'
			},
			children: [{ text: 'x' }]
		};

		expect(convert(element)).toEqual([
			{
				tag: 'mi',
				attributes: { mathvariant: 'normal', class: 'math-left', style: 'color: #ff0000' },
				children: ['x']
			}
		]);
	});

	it.each(['annotation-xml', 'semantics', 'maction', 'script', 'img', 'a', 'svg'])(
		'refuses the element %s',
		(type) => {
			expect(() => convert({ type, attributes: {}, children: [] })).toThrow(
				UnrenderableFormulaError
			);
		}
	);

	it('refuses nodes that are no MathML', () => {
		expect(() => convert({ src: 'https://example.org/x.png', alt: 'x' })).toThrow(
			UnrenderableFormulaError
		);
		expect(() =>
			convert({ href: 'https://example.org', attributes: {}, classes: [], children: [] })
		).toThrow(UnrenderableFormulaError);
	});
});
