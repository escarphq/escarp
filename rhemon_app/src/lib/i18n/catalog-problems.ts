// SPDX-License-Identifier: AGPL-3.0-only

import { parse, type PluralCategory, type Select } from '@messageformat/parser';

type MessageToken = Select['cases'][number]['tokens'][number];
type Catalog = Readonly<Record<string, unknown>>;

const CATALOG_METADATA_KEY = '$schema';
const MESSAGE_KEY_PATTERN = /^[a-z][a-z0-9]*(?:_[a-z0-9]+)+$/;
const SUPPORTED_FORMATS: ReadonlySet<string> = new Set(['number', 'date', 'time']);

export function findCatalogProblems(locale: string, catalog: Catalog, baseCatalog: Catalog) {
	const problems: string[] = [];
	for (const key of listMessageKeys(baseCatalog)) {
		if (!Object.hasOwn(catalog, key)) problems.push(`${key}: missing`);
	}
	for (const key of listMessageKeys(catalog)) {
		if (!MESSAGE_KEY_PATTERN.test(key)) problems.push(`${key}: invalid key`);
		if (!Object.hasOwn(baseCatalog, key)) {
			problems.push(`${key}: not in the base catalog`);
			continue;
		}
		for (const problem of findMessageProblems(locale, catalog[key], baseCatalog[key])) {
			problems.push(`${key}: ${problem}`);
		}
	}
	return problems;
}

function listMessageKeys(catalog: Catalog): string[] {
	return Object.keys(catalog).filter((key) => key !== CATALOG_METADATA_KEY);
}

function findMessageProblems(locale: string, message: unknown, baseMessage: unknown): string[] {
	if (typeof message !== 'string') return ['not a string'];
	if (message.trim() === '') return ['empty'];
	let tokens: MessageToken[];
	try {
		tokens = parseMessage(locale, message);
	} catch (error) {
		return [`invalid ICU message: ${error instanceof Error ? error.message : String(error)}`];
	}
	const problems = findTokenProblems(tokens);
	const parameters = describeParameters(tokens);
	const baseParameters = describeBaseParameters(baseMessage);
	if (baseParameters !== undefined && parameters !== baseParameters) {
		problems.push(`expected parameters [${baseParameters}], found [${parameters}]`);
	}
	return problems;
}

function parseMessage(locale: string, message: string): MessageToken[] {
	return parse(message, {
		strict: true,
		cardinal: listPluralCategories(locale, 'cardinal'),
		ordinal: listPluralCategories(locale, 'ordinal')
	});
}

function listPluralCategories(locale: string, type: Intl.PluralRuleType): PluralCategory[] {
	return new Intl.PluralRules(locale, { type }).resolvedOptions().pluralCategories;
}

function findTokenProblems(tokens: readonly MessageToken[]): string[] {
	return tokens.flatMap((token) => {
		if (token.type === 'function' && !SUPPORTED_FORMATS.has(token.key)) {
			return [`unsupported format "${token.key}"`];
		}
		if (!('cases' in token)) return [];
		const problems = token.cases.flatMap((branch) => findTokenProblems(branch.tokens));
		if (!token.cases.some((branch) => branch.key === 'other')) {
			problems.push(`"${token.arg}" has no "other" case`);
		}
		return problems;
	});
}

function describeBaseParameters(baseMessage: unknown): string | undefined {
	if (typeof baseMessage !== 'string') return undefined;
	try {
		return describeParameters(parse(baseMessage, { strict: true }));
	} catch {
		return undefined;
	}
}

function describeParameters(tokens: readonly MessageToken[]): string {
	return [...new Set(listParameters(tokens))].sort().join(', ');
}

function listParameters(tokens: readonly MessageToken[]): string[] {
	return tokens.flatMap((token) => {
		if (!('arg' in token)) return [];
		if (!('cases' in token)) return [token.arg];
		return [token.arg, ...token.cases.flatMap((branch) => listParameters(branch.tokens))];
	});
}
