// SPDX-License-Identifier: AGPL-3.0-only

import { renderSingleFormula, type Formula } from '#lib/features/formulas/document-formulas.ts';
import type { FormulaResult } from '#lib/features/formulas/render-formula.ts';

export class FormulaPreview {
	result = $state.raw<FormulaResult | undefined>();

	constructor(readFormula: () => Formula) {
		$effect.pre(() => {
			const request = new AbortController();
			void this.#show(readFormula(), request.signal);
			return () => request.abort();
		});
	}

	async #show(formula: Formula, signal: AbortSignal) {
		const result = await renderSingleFormula(formula, signal);
		if (!signal.aborted) this.result = result;
	}
}
