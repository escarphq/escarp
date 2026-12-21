// SPDX-License-Identifier: AGPL-3.0-only

import temml from 'temml';
import { MAX_FORMULA_LENGTH, MAX_INLINE_FORMULA_LENGTH } from '#lib/features/documents/limits.ts';
import { isLongerThan } from '#lib/features/documents/plain-text.ts';
import { convertMathChildren } from './convert-math.ts';
import { UnrenderableFormulaError, type FormulaProblem } from './formula-problem.ts';
import type { FormulaDisplay, RenderedFormula } from './math-tree.ts';

export type FormulaResult =
	| { formula: RenderedFormula; problem?: undefined }
	| { formula?: undefined; problem: FormulaProblem };

const MAX_EXPANSIONS = 1000;
const MAX_BUILD_COST = 20_000;
const REPEATED_BUILD_COST = 3;
const MAX_SIZE_EM = 40;
const MAX_SIZE_PT = 480;
const ERROR_CONTEXT_LENGTH = 15;

const COMMAND = /\\(?:[a-zA-Z@]+|[^])/g;
const UNDERLINE = /\u0332/g;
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

const MAX_LENGTHS: Readonly<Record<FormulaDisplay, number>> = {
	block: MAX_FORMULA_LENGTH,
	inline: MAX_INLINE_FORMULA_LENGTH
};

function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === 'object' && value !== null;
}

function findSourceProblem(tex: string, display: FormulaDisplay): FormulaProblem | undefined {
	if (tex.trim() === '') return { code: 'empty' };
	if (isLongerThan(tex, MAX_LENGTHS[display])) return { code: 'tooLong' };
	for (const { 0: command, index } of tex.matchAll(COMMAND)) {
		if (DEFINITIONS.has(command)) return { code: 'definition', command, position: index };
		if (command.length > 2 && command.includes('@')) {
			return { code: 'unknownCommand', command, position: index };
		}
	}
	return undefined;
}

function isBuiltRepeatedly(node: Record<string, unknown>): boolean {
	return (
		node.type === 'cancelto' ||
		(node.type === 'lap' && node.alignment === 'llap') ||
		(typeof node.name === 'string' && node.name.startsWith('\\equilibrium'))
	);
}

function countPaddedCells(node: Record<string, unknown>): number {
	if (node.type !== 'array' || !Array.isArray(node.body)) return 0;
	const longestRow = node.body.reduce(
		(longest: number, row) => Math.max(longest, Array.isArray(row) ? row.length : 0),
		0
	);
	return node.body.length * longestRow;
}

function measureBuildCost(node: unknown): number {
	if (Array.isArray(node)) {
		return node.reduce((cost: number, child) => cost + measureBuildCost(child), 0);
	}
	if (!isRecord(node)) return 0;
	const children = Object.entries(node).reduce(
		(cost, [key, value]) => (key === 'loc' ? cost : cost + measureBuildCost(value)),
		1 + countPaddedCells(node)
	);
	return isBuiltRepeatedly(node) ? children * REPEATED_BUILD_COST : children;
}

function readPosition(error: Error, tex: string): number | undefined {
	const { position } = error as { position?: unknown };
	if (typeof position !== 'number') return undefined;
	const context = error.message.split(/ at position \d+: \n/)[1]?.replace(UNDERLINE, '');
	const start = Math.max(position - ERROR_CONTEXT_LENGTH, 0);
	const excerpt = context?.replace(/^…|…$/g, '');
	return excerpt !== undefined && tex.startsWith(excerpt, start) ? position : undefined;
}

function describeParseError(error: Error, tex: string): FormulaProblem {
	const { message } = error;
	const position = readPosition(error, tex);
	const [, untrusted] = /"(\\[^"]+)" is not trusted/.exec(message) ?? [];
	if (untrusted) return { code: 'unsupported', command: untrusted };
	const [, unknown] =
		/(?:Unsupported function name|Undefined control sequence): (\\\S+)/.exec(message) ?? [];
	if (unknown) return { code: 'unknownCommand', command: unknown, position };
	if (message.includes('Too many expansions')) return { code: 'tooComplex' };
	if (message.includes(' at end of input') || message.includes("got 'EOF'")) {
		return { code: 'unfinished' };
	}
	if (/Double (?:sub|super)script/.test(message)) return { code: 'doubleScript', position };
	return { code: 'syntax', position };
}

function describeError(error: unknown, tex: string): FormulaProblem {
	if (error instanceof UnrenderableFormulaError) return error.problem;
	if (error instanceof RangeError) return { code: 'tooComplex' };
	return error instanceof Error ? describeParseError(error, tex) : { code: 'syntax' };
}

function convertFormula(tex: string, display: FormulaDisplay): RenderedFormula {
	const createOptions = () => ({
		displayMode: display === 'block',
		throwOnError: true,
		trust: false,
		wrap: display === 'inline' ? ('tex' as const) : ('none' as const),
		maxExpand: MAX_EXPANSIONS,
		maxSize: [MAX_SIZE_EM, MAX_SIZE_PT] satisfies [number, number]
	});
	if (measureBuildCost(temml.__parse(tex, createOptions())) > MAX_BUILD_COST) {
		throw new UnrenderableFormulaError({ code: 'tooComplex' });
	}
	const children = convertMathChildren(temml.__renderToMathMLTree(tex, createOptions()));
	return { display, children };
}

export function renderFormula(tex: string, display: FormulaDisplay): FormulaResult {
	const problem = findSourceProblem(tex, display);
	if (problem) return { problem };
	try {
		return { formula: convertFormula(tex, display) };
	} catch (error) {
		return { problem: describeError(error, tex) };
	}
}
