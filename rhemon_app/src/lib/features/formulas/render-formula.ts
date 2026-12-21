// SPDX-License-Identifier: AGPL-3.0-only

import temml from 'temml';
import { convertMathChildren } from './convert-math.ts';
import { findSourceProblem } from './find-source-problem.ts';
import { UnrenderableFormulaError, type FormulaProblem } from './formula-problem.ts';
import type { FormulaDisplay, RenderedFormula } from './math-tree.ts';
import { createParsingGuards } from './parsing-guards.ts';

export type FormulaResult =
	| { formula: RenderedFormula; problem?: undefined }
	| { formula?: undefined; problem: FormulaProblem };

const MAX_EXPANSIONS = 1000;
const MAX_BUILD_COST = 20_000;
const REPEATED_BUILD_COST = 3;
const MAX_SIZE_EM = 40;
const MAX_SIZE_PT = 480;
const ERROR_CONTEXT_LENGTH = 15;

const UNDERLINE = /\u0332/g;

function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === 'object' && value !== null;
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
		1
	);
	return node.body.length * longestRow;
}

function assertAffordable(root: unknown) {
	let cost = 0;
	const visit = (node: unknown, weight: number) => {
		if (Array.isArray(node)) {
			for (const child of node) visit(child, weight);
			return;
		}
		if (!isRecord(node)) return;
		const nodeWeight = isBuiltRepeatedly(node) ? weight * REPEATED_BUILD_COST : weight;
		cost += nodeWeight * (1 + countPaddedCells(node));
		if (cost > MAX_BUILD_COST) throw new UnrenderableFormulaError({ code: 'tooComplex' });
		for (const [key, value] of Object.entries(node)) {
			if (key !== 'loc') visit(value, nodeWeight);
		}
	};
	visit(root, 1);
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
		macros: createParsingGuards(),
		maxExpand: MAX_EXPANSIONS,
		maxSize: [MAX_SIZE_EM, MAX_SIZE_PT] satisfies [number, number]
	});
	assertAffordable(temml.__parse(tex, createOptions()));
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
