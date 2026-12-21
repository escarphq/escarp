// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { checkMathAttribute, formatMathStyle } from './math-values.ts';

describe('math values', () => {
	it('leaves out missing values', () => {
		expect(formatMathStyle({ color: undefined, borderTop: null, fontWeight: 'bold' })).toBe(
			'font-weight: bold'
		);
		expect(checkMathAttribute('mathcolor', undefined)).toBeUndefined();
	});
});
