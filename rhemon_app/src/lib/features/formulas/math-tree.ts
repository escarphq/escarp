// SPDX-License-Identifier: AGPL-3.0-only

export interface MathElement {
	tag: string;
	attributes: Readonly<Record<string, string>>;
	children: readonly MathTree[];
}

export type MathTree = string | MathElement;

export type FormulaDisplay = 'block' | 'inline';

export interface RenderedFormula {
	display: FormulaDisplay;
	children: readonly MathTree[];
}

export type FormulaResolver = (tex: string, display: FormulaDisplay) => RenderedFormula | undefined;

export function countMathElements(children: readonly MathTree[]): number {
	return children.reduce(
		(count, child) =>
			count + (typeof child === 'string' ? 0 : 1 + countMathElements(child.children)),
		0
	);
}
