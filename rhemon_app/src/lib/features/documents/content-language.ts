// SPDX-License-Identifier: AGPL-3.0-only

import { UNDETERMINED_LANGUAGE } from './content-languages.ts';

const RIGHT_TO_LEFT_SCRIPTS: ReadonlySet<string> = new Set([
	'Adlm',
	'Arab',
	'Avst',
	'Hebr',
	'Nkoo',
	'Rohg',
	'Syrc',
	'Thaa'
]);

export type TextDirection = 'ltr' | 'rtl';

export function readContentLanguage(value: unknown): string {
	const tag = typeof value === 'string' ? parseLocale(value)?.toString() : undefined;
	if (!tag || tag.split('-')[0] === UNDETERMINED_LANGUAGE) return '';
	return tag;
}

export function getContentDirection(language: string | undefined): TextDirection | undefined {
	const script = parseLocale(readContentLanguage(language))?.maximize().script;
	if (!script) return undefined;
	return RIGHT_TO_LEFT_SCRIPTS.has(script) ? 'rtl' : 'ltr';
}

function parseLocale(tag: string): Intl.Locale | undefined {
	try {
		return new Intl.Locale(tag);
	} catch {
		return undefined;
	}
}
