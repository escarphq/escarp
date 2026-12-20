// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import specification from '../../../../../rhemon_docs/openapi.yaml?raw';
import { CONTENT_LANGUAGES, UNDETERMINED_LANGUAGE } from './content-languages.ts';

function readPublishedLanguages(): string[] {
	const schema = /^ {4}ContentLanguage:\n(?: {6}.*\n)+/m.exec(specification)?.[0] ?? '';
	return Array.from(schema.matchAll(/^ {8}- "(.+)"$/gm), ([, language]) => language);
}

describe('content languages', () => {
	it('match the languages of the public API', () => {
		expect([UNDETERMINED_LANGUAGE, ...CONTENT_LANGUAGES]).toEqual(readPublishedLanguages());
	});
});
