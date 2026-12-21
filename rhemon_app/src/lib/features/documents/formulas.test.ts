// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { withoutUnknownMathFields } from './formulas.ts';

describe('withoutUnknownMathFields', () => {
	it.each([
		['a\nb\u0007c', 'a b c'],
		['  x squared ', 'x squared'],
		[' \n\t', undefined],
		['', undefined],
		[undefined, undefined]
	])('cleans the description %j', (alt, expected) => {
		const cleaned = withoutUnknownMathFields({ type: 'math', tex: 'x', alt });

		expect(cleaned).toStrictEqual(
			expected === undefined
				? { type: 'math', tex: 'x' }
				: { type: 'math', tex: 'x', alt: expected }
		);
	});
});
