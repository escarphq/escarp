// SPDX-License-Identifier: AGPL-3.0-only

import type { FormulaProblem } from '#lib/features/formulas/formula-problem.ts';
import { m } from '#lib/paraglide/messages.js';

function describeReason(problem: FormulaProblem): string {
	switch (problem.code) {
		case 'empty':
			return m.studio_formula_problem_empty();
		case 'tooLong':
			return m.studio_formula_problem_too_long();
		case 'tooComplex':
			return m.studio_formula_problem_too_complex();
		case 'unfinished':
			return m.studio_formula_problem_unfinished();
		case 'unsupported':
			return problem.command
				? m.studio_formula_problem_unsupported_command({ command: problem.command })
				: m.studio_formula_problem_unsupported();
		case 'definition':
			return m.studio_formula_problem_definition({ command: problem.command });
		case 'unknownCommand':
			return m.studio_formula_problem_unknown_command({ command: problem.command });
		case 'doubleScript':
			return m.studio_formula_problem_double_script();
		case 'syntax':
			return m.studio_formula_problem_syntax();
	}
}

export function describeFormulaProblem(problem: FormulaProblem): string {
	const reason = describeReason(problem);
	const position = 'position' in problem ? problem.position : undefined;
	return position === undefined
		? reason
		: m.studio_formula_problem_at({ reason, position: position + 1 });
}
