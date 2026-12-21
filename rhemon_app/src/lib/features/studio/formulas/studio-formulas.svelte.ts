// SPDX-License-Identifier: AGPL-3.0-only

import { untrack } from 'svelte';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import {
	examineDocumentFormulas,
	NO_FORMULAS,
	type ExaminedFormulas
} from '#lib/features/formulas/document-formulas.ts';
import { createFormulaKey } from '#lib/features/formulas/formula-cache.ts';
import type { FormulaDisplay, FormulaResolver } from '#lib/features/formulas/math-tree.ts';
import type { FormulaResult } from '#lib/features/formulas/render-formula.ts';
import { findStandIns, NO_STAND_INS } from './stand-in-formulas.ts';

function isUnchanged(previous: ExaminedFormulas, next: ExaminedFormulas): boolean {
	return (
		previous.size === next.size &&
		[...next].every(([key, result]) => previous.has(key) && previous.get(key) === result)
	);
}

export class StudioFormulas {
	examined = $state.raw<ExaminedFormulas>(NO_FORMULAS);
	#standIns = $state.raw(NO_STAND_INS);
	#document: ArticleDocument | undefined;
	#examination: AbortController | undefined;

	async examine(document: ArticleDocument): Promise<void> {
		this.stop();
		const { signal } = (this.#examination = new AbortController());
		this.#standIns = untrack(() => findStandIns(this.#document, document, this.resolve));
		this.#document = document;
		const examined = await examineDocumentFormulas(document, signal);
		if (signal.aborted) return;
		if (!isUnchanged(this.examined, examined)) this.examined = examined;
		this.#standIns = NO_STAND_INS;
	}

	stop() {
		this.#examination?.abort();
	}

	readonly find = (tex: string, display: FormulaDisplay): FormulaResult | undefined =>
		this.examined.get(createFormulaKey(tex, display));

	readonly resolve: FormulaResolver = (tex, display) => {
		const key = createFormulaKey(tex, display);
		return this.examined.has(key) ? this.examined.get(key)?.formula : this.#standIns.get(key);
	};
}
