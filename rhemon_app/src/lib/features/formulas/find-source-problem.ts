// SPDX-License-Identifier: AGPL-3.0-only

import { MAX_FORMULA_LENGTH, MAX_INLINE_FORMULA_LENGTH } from '#lib/features/documents/limits.ts';
import { isLongerThan } from '#lib/features/documents/plain-text.ts';
import type { FormulaProblem } from './formula-problem.ts';
import type { FormulaDisplay } from './math-tree.ts';

const MAX_NESTING = 50;
const MAX_CHEMISTRY_NESTING = 3;
const MAX_UNIT_SLASHES = 4;

const MAX_LENGTHS: Readonly<Record<FormulaDisplay, number>> = {
	block: MAX_FORMULA_LENGTH,
	inline: MAX_INLINE_FORMULA_LENGTH
};

const TOKEN =
	/\\(?:[a-zA-Z@]+|[^])|%(?![\u0300-\u036f])[^\n]*|\{(?![\u0300-\u036f])|\}(?![\u0300-\u036f])/g;
const ARGUMENT_START = /\s*\{/y;
const NOTHING_LEFT = /\s*$/y;
const ENVIRONMENT_NAME = /\s*\{\s*([a-zA-Z]+\*?)\s*\}/y;
const UNFINISHED_ENVIRONMENT = /\s*(?:\{\s*[a-zA-Z]*\*?\s*)?$/y;
const COLUMN_COUNT = /\s*\{\s*\d{1,2}\s*\}/y;
const COLUMN_COUNT_ENVIRONMENTS: ReadonlySet<string> = new Set([
	'alignat',
	'alignat*',
	'alignedat',
	'alignedat*'
]);
export const DEFINITIONS: ReadonlySet<string> = new Set([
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
const UNSUPPORTED: ReadonlySet<string> = new Set([
	'\\verb',
	'\\pdv',
	'\\expandafter',
	'\\noexpand',
	'\\TextOrMath',
	'\\includegraphics'
]);
const CHEMISTRY: ReadonlySet<string> = new Set(['\\ce', '\\pu']);
const OPENERS: ReadonlySet<string> = new Set(['{', '\\begin', '\\left']);
const CLOSED_COMMANDS: ReadonlyMap<string, string> = new Map([
	['\\end', '\\begin'],
	['\\right', '\\left']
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

function findChemistryProblem(
	tex: string,
	command: string,
	position: number
): FormulaProblem | undefined {
	const start = position + command.length;
	if (matchAt(ARGUMENT_START, tex, start)) return undefined;
	return matchAt(NOTHING_LEFT, tex, start) ? { code: 'unfinished' } : { code: 'syntax', position };
}

function findCommandProblem(
	tex: string,
	command: string,
	position: number
): FormulaProblem | undefined {
	if (DEFINITIONS.has(command)) return { code: 'definition', command, position };
	if (UNSUPPORTED.has(command)) return { code: 'unsupported', command };
	if (command.length > 2 && command.includes('@')) {
		return { code: 'unknownCommand', command, position };
	}
	if (command === '\\begin') return findEnvironmentProblem(tex, position);
	return CHEMISTRY.has(command) ? findChemistryProblem(tex, command, position) : undefined;
}

function updateOpeners(openers: string[], token: string) {
	if (OPENERS.has(token)) {
		openers.push(token);
	} else if (token === '}') {
		const brace = openers.lastIndexOf('{');
		if (brace !== -1) openers.length = brace;
	} else if (openers.length > 0 && openers.at(-1) === CLOSED_COMMANDS.get(token)) {
		openers.pop();
	}
}

function countSlashes(text: string): number {
	return text.split('/').length - 1;
}

export function findSourceProblem(
	tex: string,
	display: FormulaDisplay
): FormulaProblem | undefined {
	if (tex.trim() === '') return { code: 'empty' };
	if (isLongerThan(tex, MAX_LENGTHS[display])) return { code: 'tooLong' };
	const openers: string[] = [];
	const chemistry: { command: string; start: number; braces: number }[] = [];
	let braces = 0;
	for (const { 0: token, index } of tex.matchAll(TOKEN)) {
		const problem = findCommandProblem(tex, token, index);
		if (problem) return problem;
		updateOpeners(openers, token);
		if (CHEMISTRY.has(token)) chemistry.push({ command: token, start: index, braces });
		if (openers.length > MAX_NESTING || chemistry.length > MAX_CHEMISTRY_NESTING) {
			return { code: 'tooComplex' };
		}
		if (token === '{') braces += 1;
		if (token !== '}' || braces === 0) continue;
		braces -= 1;
		const innermost = chemistry.at(-1);
		if (innermost?.braces !== braces) continue;
		chemistry.pop();
		const slashes =
			innermost.command === '\\pu' ? countSlashes(tex.slice(innermost.start, index)) : 0;
		if (slashes > MAX_UNIT_SLASHES) return { code: 'tooComplex' };
	}
	return chemistry.length > 0 ? { code: 'unfinished' } : undefined;
}
