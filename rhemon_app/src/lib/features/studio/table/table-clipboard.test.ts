// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { splitSeparatedText } from './table-clipboard.ts';

describe('separated text', () => {
	it.each([
		[
			'a\tb\r\nc\td\r\n',
			[
				['a', 'b'],
				['c', 'd']
			]
		],
		[
			'a\t\n\tb',
			[
				['a', ''],
				['', 'b']
			]
		],
		['"two\nlines"\t"a ""quoted"" word"', [['two\nlines', 'a "quoted" word']]],
		['5" pipe\t"open', [['5" pipe', '"open']]],
		['"said" he\tb', [['"said" he', 'b']]],
		['""\tb', [['', 'b']]]
	])('splits %j into cells', (text, rows) => {
		expect(splitSeparatedText(text)).toEqual(rows);
	});
});
