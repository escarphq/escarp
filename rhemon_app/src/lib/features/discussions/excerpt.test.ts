// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { shortenText } from './excerpt.ts';

describe('shortenText', () => {
	it('joins lines and keeps short text', () => {
		expect(shortenText(' Which\n\n source? ', 200)).toBe('Which source?');
	});

	it('cuts long text between words', () => {
		const shortened = shortenText('granite '.repeat(60), 200);

		expect(shortened).toMatch(/^(granite )+…$/);
		expect(shortened.length).toBeLessThanOrEqual(202);
	});

	it('never splits a character of a long word', () => {
		expect(shortenText('🪨'.repeat(300), 200)).toBe(`${'🪨'.repeat(200)} …`);
	});
});
