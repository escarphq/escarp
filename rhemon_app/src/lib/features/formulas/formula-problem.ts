// SPDX-License-Identifier: AGPL-3.0-only

export type FormulaProblem =
	| { code: 'empty' }
	| { code: 'tooLong' }
	| { code: 'tooComplex' }
	| { code: 'unfinished' }
	| { code: 'unsupported'; command?: string }
	| { code: 'definition'; command: string; position?: number }
	| { code: 'unknownCommand'; command: string; position?: number }
	| { code: 'doubleScript'; position?: number }
	| { code: 'syntax'; position?: number };

export class UnrenderableFormulaError extends Error {
	readonly problem: FormulaProblem;

	constructor(problem: FormulaProblem) {
		super(problem.code);
		this.problem = problem;
	}
}
