// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';

export interface FormulaSnippet {
	template: string;
	preview: string;
	label: string;
}

export interface SnippetGroup {
	id: string;
	symbol: string;
	label: string;
	snippets: readonly FormulaSnippet[];
}

export interface TextSelection {
	start: number;
	end: number;
}

export interface SnippetInsertion {
	text: string;
	caret: number;
}

const SLOT = '#';
const EMPTY_ARGUMENT = '{}';
const ENDS_WITH_COMMAND = /\\[a-zA-Z]+$/;
const STARTS_WITH_LETTER = /^[a-zA-Z]/;

const GREEK_LETTERS =
	'alpha beta gamma delta epsilon varepsilon zeta eta theta iota kappa lambda mu nu xi pi rho sigma tau varphi chi psi omega Gamma Delta Theta Lambda Xi Pi Sigma Phi Psi Omega';
const RELATIONS =
	'le ge ne approx equiv sim propto ll gg in notin subset subseteq cup cap forall exists land lor neg to mapsto Rightarrow Leftrightarrow perp parallel pm times cdot div';

function listCommands(names: string): FormulaSnippet[] {
	return names.split(' ').map((name) => {
		const command = `\\${name}`;
		return { template: command, preview: command, label: command };
	});
}

function createMatrixSnippet(environment: string, label: string): FormulaSnippet {
	return {
		template: `\\begin{${environment}} # & \\\\ & \\end{${environment}}`,
		preview: `\\begin{${environment}} a & b \\\\ c & d \\end{${environment}}`,
		label
	};
}

export const SNIPPET_GROUPS: readonly SnippetGroup[] = [
	{
		id: 'structures',
		symbol: 'x²',
		get label() {
			return m.studio_formula_group_structures();
		},
		get snippets() {
			return [
				{ template: '\\frac{#}{}', preview: '\\frac{a}{b}', label: m.studio_formula_fraction() },
				{ template: '\\sqrt{#}', preview: '\\sqrt{x}', label: m.studio_formula_root() },
				{ template: '\\sqrt[]{#}', preview: '\\sqrt[n]{x}', label: m.studio_formula_nth_root() },
				{ template: '^{#}', preview: 'x^n', label: m.studio_formula_power() },
				{ template: '_{#}', preview: 'x_i', label: m.studio_formula_index() },
				{ template: '_{#}^{}', preview: 'x_i^n', label: m.studio_formula_index_and_power() },
				{
					template: '\\left( # \\right)',
					preview: '\\left( x \\right)',
					label: m.studio_formula_parentheses()
				},
				{ template: '\\vec{#}', preview: '\\vec{v}', label: m.studio_formula_vector() },
				{ template: '\\overline{#}', preview: '\\overline{x}', label: m.studio_formula_overline() },
				{ template: '\\text{#}', preview: '\\text{ab}', label: m.studio_formula_text() }
			];
		}
	},
	{
		id: 'calculus',
		symbol: '∑',
		get label() {
			return m.studio_formula_group_calculus();
		},
		get snippets() {
			return [
				{ template: '\\sum_{#}^{} ', preview: '\\sum_i^n', label: m.studio_formula_sum() },
				{ template: '\\prod_{#}^{} ', preview: '\\prod_i^n', label: m.studio_formula_product() },
				{ template: '\\int_{#}^{} ', preview: '\\int_a^b', label: m.studio_formula_integral() },
				{ template: '\\lim_{#} ', preview: '\\lim', label: m.studio_formula_limit() },
				{
					template: '\\frac{\\mathrm{d}}{\\mathrm{d}#} ',
					preview: '\\frac{\\mathrm{d}}{\\mathrm{d}x}',
					label: m.studio_formula_derivative()
				},
				...listCommands('partial nabla infty')
			];
		}
	},
	{
		id: 'greek',
		symbol: 'α',
		get label() {
			return m.studio_formula_group_greek();
		},
		snippets: listCommands(GREEK_LETTERS)
	},
	{
		id: 'relations',
		symbol: '≤',
		get label() {
			return m.studio_formula_group_relations();
		},
		snippets: listCommands(RELATIONS)
	},
	{
		id: 'matrices',
		symbol: '[ ]',
		get label() {
			return m.studio_formula_group_matrices();
		},
		get snippets() {
			return [
				createMatrixSnippet('pmatrix', m.studio_formula_matrix_round()),
				createMatrixSnippet('bmatrix', m.studio_formula_matrix_square()),
				createMatrixSnippet('vmatrix', m.studio_formula_determinant()),
				createMatrixSnippet('cases', m.studio_formula_cases()),
				{
					template: '\\begin{aligned} # &= \\\\ &= \\end{aligned}',
					preview: '\\begin{aligned} a &= b \\\\ &= c \\end{aligned}',
					label: m.studio_formula_aligned()
				}
			];
		}
	}
];

export function insertSnippet(
	source: string,
	{ start, end }: TextSelection,
	template: string
): SnippetInsertion {
	const [before, after] = template.split(SLOT) as [string, string | undefined];
	const selected = source.slice(start, end);
	const inserted = after === undefined ? before : before + selected + after;
	const needsSpace = ENDS_WITH_COMMAND.test(inserted) && STARTS_WITH_LETTER.test(source.slice(end));
	const text = needsSpace ? `${inserted} ` : inserted;
	if (after === undefined) return { text, caret: start + text.length };
	if (selected === '') return { text, caret: start + before.length };
	const nextArgument = after.indexOf(EMPTY_ARGUMENT);
	const slotEnd = before.length + selected.length;
	return { text, caret: start + (nextArgument === -1 ? text.length : slotEnd + nextArgument + 1) };
}
