// SPDX-License-Identifier: AGPL-3.0-only

import { MAX_FORMULA_LENGTH, MAX_INLINE_FORMULA_LENGTH } from '#lib/features/documents/limits.ts';
import { isLongerThan } from '#lib/features/documents/plain-text.ts';
import type { FormulaProblem } from './formula-problem.ts';
import type { FormulaDisplay } from './math-tree.ts';

const MAX_NESTING = 50;
const MAX_UNIT_SLASHES = 4;

const MAX_LENGTHS: Readonly<Record<FormulaDisplay, number>> = {
	block: MAX_FORMULA_LENGTH,
	inline: MAX_INLINE_FORMULA_LENGTH
};

const TOKEN =
	/\\(?:[a-zA-Z@]+|[^])|%(?![\u0300-\u036f])[^\n]*|\{|\}(?![\u0300-\u036f])|\/(?![\u0300-\u036f])/g;
const ENVIRONMENT_NAME = /\s*\{\s*([a-zA-Z]+\*?)\s*\}/y;
const UNFINISHED_ENVIRONMENT = /\s*(?:\{\s*[a-zA-Z]*\*?\s*)?$/y;
const COLUMN_COUNT = /\s*\{\s*\d{1,2}\s*\}/y;
const COLUMN_COUNT_ENVIRONMENTS: ReadonlySet<string> = new Set([
	'alignat',
	'alignat*',
	'alignedat',
	'alignedat*'
]);
const DEFINITIONS: ReadonlySet<string> = new Set([
	'\\def',
	'\\gdef',
	'\\edef',
	'\\xdef',
	'\\let',
	'\\futurelet',
	'\\global',
	'\\long',
	'\\newcommand',
	'\\renewcommand',
	'\\providecommand',
	'\\definecolor'
]);
const NESTING: ReadonlyMap<string, number> = new Map([
	['{', 1],
	['}', -1],
	['\\begin', 1],
	['\\end', -1],
	['\\left', 1],
	['\\right', -1]
]);

function matchAt(pattern: RegExp, text: string, index: number): RegExpExecArray | null {
	pattern.lastIndex = index;
	return pattern.exec(text);
}

function findEnvironmentProblem(tex: string, position: number): FormulaProblem | undefined {
	const start = position + '\\begin'.length;
	const environment = matchAt(ENVIRONMENT_NAME, tex, start);
	if (!environment) {
		return matchAt(UNFINISHED_ENVIRONMENT, tex, start)
			? { code: 'unfinished' }
			: { code: 'syntax', position };
	}
	const [{ length }, name] = environment;
	const isCounted =
		!COLUMN_COUNT_ENVIRONMENTS.has(name) || matchAt(COLUMN_COUNT, tex, start + length);
	return isCounted ? undefined : { code: 'syntax', position };
}

function findCommandProblem(
	tex: string,
	command: string,
	position: number
): FormulaProblem | undefined {
	if (DEFINITIONS.has(command)) return { code: 'definition', command, position };
	if (command === '\\verb') return { code: 'unsupported', command };
	if (command.length > 2 && command.includes('@')) {
		return { code: 'unknownCommand', command, position };
	}
	return command === '\\begin' ? findEnvironmentProblem(tex, position) : undefined;
}

export function findSourceProblem(
	tex: string,
	display: FormulaDisplay
): FormulaProblem | undefined {
	if (tex.trim() === '') return { code: 'empty' };
	if (isLongerThan(tex, MAX_LENGTHS[display])) return { code: 'tooLong' };
	let nesting = 0;
	let unit: { nesting: number; slashes: number } | undefined;
	for (const { 0: token, index } of tex.matchAll(TOKEN)) {
		const problem = findCommandProblem(tex, token, index);
		if (problem) return problem;
		nesting = Math.max(nesting + (NESTING.get(token) ?? 0), 0);
		if (token === '\\pu') unit ??= { nesting, slashes: 0 };
		else if (unit && token === '}' && nesting <= unit.nesting) unit = undefined;
		else if (unit && token === '/') unit.slashes += 1;
		if (nesting > MAX_NESTING || (unit && unit.slashes > MAX_UNIT_SLASHES)) {
			return { code: 'tooComplex' };
		}
	}
	return undefined;
}
