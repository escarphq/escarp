// SPDX-License-Identifier: AGPL-3.0-only

import type { ArticleDocument } from '#lib/features/documents/types.ts';
import { renderWithinTurn } from '#lib/features/formulas/cached-rendering.ts';
import {
	examineDocumentFormulas,
	NO_FORMULAS,
	type ExaminedFormulas
} from '#lib/features/formulas/document-formulas.ts';
import { createFormulaKey } from '#lib/features/formulas/formula-cache.ts';
import type { FormulaDisplay, FormulaResolver } from '#lib/features/formulas/math-tree.ts';
import type { FormulaResult } from '#lib/features/formulas/render-formula.ts';

function isUnchanged(previous: ExaminedFormulas, next: ExaminedFormulas): boolean {
	return (
		previous.size === next.size &&
		[...next].every(([key, result]) => previous.has(key) && previous.get(key) === result)
	);
}

export class StudioFormulas {
	examined = $state.raw<ExaminedFormulas>(NO_FORMULAS);
	#examination: AbortController | undefined;

	async examine(document: ArticleDocument): Promise<void> {
		this.stop();
		const { signal } = (this.#examination = new AbortController());
		const examined = await examineDocumentFormulas(document, signal);
		if (!signal.aborted && !isUnchanged(this.examined, examined)) this.examined = examined;
	}

	stop() {
		this.#examination?.abort();
	}

	readonly find = (tex: string, display: FormulaDisplay): FormulaResult | undefined => {
		const key = createFormulaKey(tex, display);
		return this.examined.has(key) ? this.examined.get(key) : renderWithinTurn(tex, display);
	};

	readonly resolve: FormulaResolver = (tex, display) => this.find(tex, display)?.formula;
}
