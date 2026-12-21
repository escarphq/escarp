// SPDX-License-Identifier: AGPL-3.0-only

import { countMathElements, type RenderedFormula } from '#lib/features/formulas/math-tree.ts';

const MAX_SHOWN_ELEMENTS = 25_000;

export class FormulaAllowance {
	#remainingElements = MAX_SHOWN_ELEMENTS;

	claim({ children }: RenderedFormula): boolean {
		const elements = countMathElements(children);
		if (elements > this.#remainingElements) return false;
		this.#remainingElements -= elements;
		return true;
	}

	release({ children }: RenderedFormula) {
		this.#remainingElements += countMathElements(children);
	}
}
