// SPDX-License-Identifier: AGPL-3.0-only

import type { ArticleDocument } from '#lib/features/documents/types.ts';
import {
	listNodeFormulas,
	type DocumentFormulas
} from '#lib/features/formulas/document-formulas.ts';
import { createFormulaKey } from '#lib/features/formulas/formula-cache.ts';
import type { FormulaResolver } from '#lib/features/formulas/math-tree.ts';

export const NO_STAND_INS: DocumentFormulas = new Map();

export function findStandIns(
	previous: ArticleDocument | undefined,
	current: ArticleDocument,
	resolvePrevious: FormulaResolver
): DocumentFormulas {
	if (!previous) return NO_STAND_INS;
	return new Map(
		Object.entries(current.nodes).flatMap(([id, node]) => {
			const previousNode = previous.nodes[id];
			if (!previousNode || previousNode === node) return [];
			const replaced = listNodeFormulas(previousNode);
			const formulas = listNodeFormulas(node);
			if (replaced.length !== formulas.length) return [];
			return formulas.flatMap(({ tex, display }, index) => {
				const standIn = resolvePrevious(replaced[index].tex, replaced[index].display);
				return standIn ? [[createFormulaKey(tex, display), standIn] as const] : [];
			});
		})
	);
}
