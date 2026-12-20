// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import specification from '../../../../../rhemon_docs/openapi.yaml?raw';
import { CONTENT_LANGUAGE_NAMES } from './content-language-names.ts';
import { CONTENT_LANGUAGES, UNDETERMINED_LANGUAGE } from './content-languages.ts';

function readPublishedLanguages(): string[] {
	const schema = /^ {4}ContentLanguage:\n(?: {6}.*\n)+/m.exec(specification)?.[0] ?? '';
	return Array.from(schema.matchAll(/^ {8}- "(.+)"$/gm), ([, language]) => language);
}

describe('content languages', () => {
	it('match the languages of the public API', () => {
		expect([UNDETERMINED_LANGUAGE, ...CONTENT_LANGUAGES]).toEqual(readPublishedLanguages());
	});

	it('have distinct English names', () => {
		const names = Object.values(CONTENT_LANGUAGE_NAMES);
		expect(Object.keys(CONTENT_LANGUAGE_NAMES)).toEqual(CONTENT_LANGUAGES);
		expect(new Set(names).size).toBe(names.length);
	});
});
